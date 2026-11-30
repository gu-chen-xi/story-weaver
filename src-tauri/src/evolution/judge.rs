//! 演进事件的模型复核（2026-11-30，用户定）。
//!
//! ## 为什么要有这一层
//!
//! 关键词表 + 护栏这条路已经加到头了：E-AI-22（「没人记得我保证过什么」被当成承诺）、
//! E-AI-40（「怕传染所以推开他」被判成冲突）都是同一个病 ——
//! **两三个字的泛词 + 无语境匹配**。每修一次就多一条护栏，治标不治本。
//!
//! 现在分两层：**关键词表负责「发现候选」（便宜、快、宽松），模型负责「判决」（准，但花钱）**。
//! 候选是关键词提出来的，模型只回答"这算不算"—— **判断题比分类题准得多**（选项少、边界清）。
//!
//! ## 覆盖哪三类
//!
//! `conflict` / `rejection` / `promise`，各一套 system 提示（`judge_system(kind)`）。
//!
//! - **rejection**（2026-11-30 同日）：词表放宽后（进了「对不起」「我不想」这类泛词），
//!   光靠词表必误判 —— 而"拒绝"是「表白被拒 → 强度 −15」的必要条件。
//! - **promise**（同日）：词表够宽、护栏 5 层，但「反讽 / 决裂」（「我保证再也不理你」）
//!   跟承诺长得一模一样，只能看语境。它只进记忆卡，判 `no` 时**只摘这一条事件**。
//! - **acceptance 不在这里**：有专用护栏（`bare_woye`），且只在关系跃迁里用 —— 用户拍板不动。
//!
//! ## 为什么是三态而不是两态
//!
//! `yes` / `no` / `unclear`。**`unclear` 必须有** ——
//! 不给模型这个出口，它就得在 yes/no 里硬选一个；而候选是关键词提出来的、带先验，
//! 它会偏向 yes（"你既然问我，大概是吧"），那等于没修。
//! 判 `unclear` 时**不生成提案**（保守）。
//!
//! ## 开关
//!
//! `evolution.judge`：`"model"`（默认，2026-11-30 用户定）或 `"rules"`（应急回退）。
//! 切回 rules 就是 2026-11-29 之前的老行为，不需要发版。
//!
//! ## 失败怎么办
//!
//! 模型调用失败 / JSON 解析失败 → **回退到关键词判定（当成 yes）**，并留痕 `model=''`。
//! 判定崩了不能连提案流程一起崩；但必须能让人从 devtools 里看出"这次是回退的"。
//!
//! ## 判定记录
//!
//! 每条结论都写 `evolution_judges`（含 `no` / `unclear`）——
//! 用户抱怨"为什么这次没提案"和"为什么又提案"是**同一个需求**：我要能看见它怎么想的。

use sqlx::SqlitePool;

/// `configs` 表里的开关键
pub const CONFIG_KEY: &str = "evolution.judge";

/// 判定结论
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    No,
    Unclear,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Yes => "yes",
            Verdict::No => "no",
            Verdict::Unclear => "unclear",
        }
    }
}

/// 建判定记录表（story 库；幂等）
pub async fn ensure_table(pool: &SqlitePool) {
    let _ = sqlx::query(
        "CREATE TABLE IF NOT EXISTS evolution_judges (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            node_id INTEGER NOT NULL,
            kind TEXT NOT NULL,
            verdict TEXT NOT NULL,
            why TEXT NOT NULL DEFAULT '',
            matched TEXT NOT NULL DEFAULT '',
            model TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
        )",
    )
    .execute(pool)
    .await;
}

/// 当前是否用模型复核（默认开）。
///
/// 注意失败方向：**library.db 读不到时返回 false（退回纯规则）** ——
/// 连配置都拿不到说明环境有问题，这时候不该再额外发请求、多花钱。
pub async fn model_enabled() -> bool {
    let Ok(lib) = crate::db::library_pool().await else {
        return false;
    };
    match crate::db::get_config(&lib, CONFIG_KEY).await {
        Ok(Some(v)) => v.trim() != "rules",
        _ => true, // 没设过 = 默认 model
    }
}

/// 判定用的静态规则（进 system，不随剧情变）
const CONFLICT_SYSTEM: &str = "\
你是剧情事件判定助手。软件的关键词表扫到了一段文字，怀疑这里发生了一次【冲突】——它会降低两个角色之间的关系强度。\
你的任务只有一个：结合下面这段**真实剧情**，判断它到底算不算冲突。

硬性规则（违反会被软件判为无效）：

1. 只判「这一轮」发生的事。更早的剧情没给你，**没写的一律不知道**，不要补脑、不要推测前因。
2. 判断依据必须是剧情里**明确写出的行为或情绪**，不许推测动机、不许替角色解释内心。
3. 下面这些**不算冲突**（它们是语气 / 动作 / 关心，不是关系恶化）：
   - 因为身体原因（发烧、受伤、太累）拒绝亲近；
   - 害羞、别扭、口是心非的抗拒；
   - 撒娇式的推拒，或讨价还价；
   - 一方为了对方健康而拦着不让做某事；
   - 玩笑、调侃、斗嘴但双方都没受伤。
4. **证据不足就选 unclear**，不要为了给出结论而选 yes。
5. `why` 里必须**原样引用**剧情中的一小段（10~30 字）作为依据，然后一句话说明。

只输出 JSON，不要任何别的话：
{\"verdict\": \"yes|no|unclear\", \"why\": \"引用原文 + 40 字以内理由\"}";

/// 拒绝判定用的静态规则（2026-11-30，跟冲突共用同一条管道）。
///
/// 跟冲突的差别：拒绝是"回应感情"，而**同一句话可能拒绝的是别的事**
/// （「对不起，我迟到了」「我不要这个」）。所以重点不是语气多激烈，
/// 而是 **有没有在回应表白**。
const REJECTION_SYSTEM: &str = "\
你是剧情事件判定助手。软件的关键词表扫到了一段文字，怀疑这里发生了一次【拒绝】——\
一个角色拒绝了另一个角色的**感情 / 表白**。\
你的任务只有一个：结合下面这段真实剧情，判断它到底算不算「拒绝感情」。

下面这些**不算**拒绝（要么是「没表态」，要么拒绝的是别的事）：

- 拒绝的是别的东西：「对不起，我迟到了」「我不要这个」「别这样（指动作）」—— 跟感情无关；
- 客气推脱、拖延：「再说吧」「让我想想」「我现在不想谈这个」—— 那是**不确定**，不是拒绝；
- 玩笑、反讽、口是心非：后面跟着软化、改口，或明显在逗对方；
- 她只是在推掉一个**具体提议**，没有对「在一起」这件事表态。

硬性规则（违反会被软件判为无效）：

1. 只判「这一轮」发生的事。更早的剧情没给你，**没写的一律不知道**。
2. 判断依据必须是剧情里**明确写出的台词或行为**，不许推测动机。
3. **证据不足就选 unclear**，不要为了给出结论而选 yes。
4. `why` 里必须**原样引用**剧情中的一小段（10~30 字）作为依据。

只输出 JSON，不要任何别的话：
{\"verdict\": \"yes|no|unclear\", \"why\": \"引用原文 + 40 字以内理由\"}";

/// 承诺判定用的静态规则（2026-11-30）。
///
/// 词表 8 个已经够宽、`promise_is_valid` 有 5 层护栏，但剩下「反讽 / 决裂」那一类
/// 跟承诺**长得一模一样**（「我保证再也不理你」「我永远不会原谅你」）——
/// 那是靠词表永远分不开的，只能看语境。
const PROMISE_SYSTEM: &str = "\
你是剧情事件判定助手。软件的关键词表扫到了一段文字，怀疑这里发生了一次【承诺】——\
一个角色对另一个角色做出了明确的许诺。\
你的任务只有一个：结合下面这段真实剧情，判断它到底算不算「承诺」。

下面这些**不算**承诺：

- 反讽 / 赌气 / 决裂：「我保证再也不理你」「我永远不会原谅你」—— 那是**断交**，不是许诺；
- 玩笑 / 夸张：「我发誓我饿了」「我保证不打死你」；
- 敷衍 / 打岔：「我保证（笑）」「行行行我发誓」—— 没有真的把话立住；
- 只是在**复述**过去的承诺（「我说过我保证过」「你答应过我的」）—— 那不是新承诺；
- 条件句（「如果我保证…」）—— 那是假设，不是许诺。

硬性规则（违反会被软件判为无效）：

1. 只判「这一轮」发生的事。更早的剧情没给你，**没写的一律不知道**。
2. 判断依据必须是剧情里**明确写出的台词或行为**，不许推测动机。
3. **证据不足就选 unclear**，不要为了给出结论而选 yes。
4. `why` 里必须**原样引用**剧情中的一小段（10~30 字）作为依据。

只输出 JSON，不要任何别的话：
{\"verdict\": \"yes|no|unclear\", \"why\": \"引用原文 + 40 字以内理由\"}";

/// 按事件类型选 system 提示（同一根管道，三套规则）
fn judge_system(kind: &str) -> &'static str {
    match kind {
        "rejection" => REJECTION_SYSTEM,
        "promise" => PROMISE_SYSTEM,
        _ => CONFLICT_SYSTEM,
    }
}

/// 组装 user 消息：场景 + 关系档位 + 剧情
fn build_user(kind: &str, day_label: &str, matched: &str, round_text: &str, tier: &str) -> String {
    let what = if kind == "rejection" {
        "拒绝"
    } else {
        "冲突"
    };
    format!(
        "【触发词】{matched}（关键词表在这里扫到了疑似{what}）\n\
         【场景】{day_label}\n\
         【两人当前关系档位】{tier}（只作背景，不要求你据此推理）\n\
         \n\
         【这一轮的剧情】\n\
         {round_text}"
    )
}

/// 对一次「疑似冲突」做模型复核。
///
/// 返回三态结论，并**无论结论如何都写一条 `evolution_judges` 记录**。
pub async fn review(
    pool: &SqlitePool,
    node_id: i64,
    day_label: &str,
    kind: &str,
    matched: &str,
    round_text: &str,
    relation_tier: &str,
) -> Verdict {
    let lib = match crate::db::library_pool().await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[judge] 打不开 library.db，回退关键词判定：{e}");
            return Verdict::Yes;
        }
    };
    let (verdict, why, model) =
        match call_model(&lib, kind, day_label, matched, round_text, relation_tier).await {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[judge] 模型复核失败，回退关键词判定：{e}");
                (
                    Verdict::Yes,
                    format!("（模型调用失败，按关键词判定）{e}"),
                    String::new(),
                )
            }
        };
    let _ = record(pool, node_id, kind, verdict, &why, matched, &model).await;
    verdict
}

/// 写一条判定记录（失败只打日志，不影响主流程）
async fn record(
    pool: &SqlitePool,
    node_id: i64,
    kind: &str,
    verdict: Verdict,
    why: &str,
    matched: &str,
    model: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evolution_judges(node_id, kind, verdict, why, matched, model)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(node_id)
    .bind(kind)
    .bind(verdict.as_str())
    .bind(why)
    .bind(matched)
    .bind(model)
    .execute(pool)
    .await
    .map(|_| ())
}

/// 调模型并解析。返回 (结论, 理由, 模型名)。
async fn call_model(
    lib: &SqlitePool,
    kind: &str,
    day_label: &str,
    matched: &str,
    round_text: &str,
    tier: &str,
) -> Result<(Verdict, String, String), String> {
    let base_url = crate::db::get_config(lib, "model.base_url")
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "https://api.deepseek.com/v1".to_string());
    let model = crate::db::get_config(lib, "model.name")
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "deepseek-v4-flash".to_string());
    let api_key = crate::keychain::get_api_key("openai_api_key".to_string())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "未设置 API Key".to_string())?;

    // temperature 0：判定要确定性，同一段剧情不该判出不同结果
    let body = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": judge_system(kind)},
            {"role": "user", "content": build_user(kind, day_label, matched, round_text, tier)}
        ],
        "max_tokens": 200,
        "temperature": 0.0,
        "stream": false,
        "thinking": {"type": "disabled"}
    });
    let url = crate::api::chat_completions_url(&base_url);
    let resp = crate::api::http_client()
        .post(&url)
        .bearer_auth(&api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("判定请求失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "判定请求 HTTP {}: {}",
            status.as_u16(),
            text.chars().take(160).collect::<String>()
        ));
    }
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("判定响应不是 JSON: {e}"))?;
    let content = v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    let (verdict, why) = parse_verdict(&content);
    Ok((verdict, why, model))
}

/// 从模型回复里抠出结论。**解析不出来一律当 `unclear`**（保守：不生成提案）。
///
/// 模型偶尔会把 JSON 包在 ``` 里，或前后多说一句，所以按第一个 `{` 到最后一个 `}` 截。
fn parse_verdict(content: &str) -> (Verdict, String) {
    let (Some(a), Some(b)) = (content.find('{'), content.rfind('}')) else {
        return (Verdict::Unclear, "（判定输出里没有 JSON）".to_string());
    };
    if a >= b {
        return (Verdict::Unclear, "（判定输出 JSON 不完整）".to_string());
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&content[a..=b]) else {
        return (Verdict::Unclear, "（判定输出 JSON 解析失败）".to_string());
    };
    // 只认 yes / no；其它（含 "unclear" 和任何非法值）都落到 unclear
    let verdict = match v["verdict"].as_str().unwrap_or("").trim() {
        "yes" => Verdict::Yes,
        "no" => Verdict::No,
        _ => Verdict::Unclear,
    };
    (verdict, v["why"].as_str().unwrap_or("").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_verdict_reads_plain_json() {
        let (v, why) = parse_verdict(r#"{"verdict":"no","why":"这是撒娇"}"#);
        assert_eq!(v, Verdict::No);
        assert_eq!(why, "这是撒娇");
    }

    #[test]
    fn parse_verdict_tolerates_fenced_json() {
        // 模型偶尔会包 ``` 或前后多说一句
        let (v, _) = parse_verdict("好的：\n```json\n{\"verdict\":\"yes\",\"why\":\"摔门\"}\n```");
        assert_eq!(v, Verdict::Yes);
    }

    #[test]
    fn parse_verdict_falls_back_to_unclear() {
        // 不是 JSON / JSON 不完整 / 非法取值 → 一律 unclear（保守，不生成提案）
        assert_eq!(parse_verdict("我觉得算吧").0, Verdict::Unclear);
        assert_eq!(parse_verdict("").0, Verdict::Unclear);
        assert_eq!(
            parse_verdict(r#"{"verdict":"maybe","why":"x"}"#).0,
            Verdict::Unclear
        );
        assert_eq!(
            parse_verdict(r#"{"why":"没有 verdict 字段"}"#).0,
            Verdict::Unclear
        );
    }

    #[test]
    fn build_user_carries_the_three_inputs() {
        // 场景 / 档位 / 触发词 都必须进 prompt —— 少一样就会退化成"信息不足乱打标签"（E-AI-21）
        let u = build_user("conflict", "第 10 天 晚间", "推开", "（她推开他）", "相识");
        assert!(u.contains("第 10 天 晚间"));
        assert!(u.contains("推开"));
        assert!(u.contains("相识"));
        assert!(u.contains("（她推开他）"));
    }

    /// 2026-11-30：同一根管道要能按 `kind` 选对提示词 —— 选错了（比如拒绝用了冲突的规则）
    /// 不会报错，只会静默判错，所以锁一条。
    #[test]
    fn judge_system_picks_by_kind() {
        let c = judge_system("conflict");
        let r = judge_system("rejection");
        let p = judge_system("promise");
        assert!(c.contains("冲突"), "conflict 应命中冲突规则");
        assert!(r.contains("拒绝感情"), "rejection 应命中拒绝规则");
        assert!(p.contains("承诺"), "promise 应命中承诺规则");
        assert_eq!(judge_system("unknown"), c, "未知 kind 兜底到冲突");
        assert_ne!(c, r);
        assert_ne!(r, p);
    }
    /// **诊断：六个角度的判定矩阵**（会真的调模型、花 token）。
    ///
    /// 跑法：`cargo test --lib diag_judge_matrix -- --ignored --nocapture`
    /// 依赖：dev 数据根（`src-tauri/target/debug/data`）+ 凭据库里有 Key。
    /// 判定记录会写进 story 5 的 `evolution_judges`（新表，不碰剧情数据）。
    #[tokio::test]
    #[ignore = "诊断用：会真的调模型"]
    async fn diag_judge_matrix() {
        // 路径从 CARGO_MANIFEST_DIR 推（= src-tauri），不写死本机绝对路径
        let dev_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("debug")
            .join("data");
        std::env::set_var("DREAMWEAVER_DATA_DIR", &dev_root);
        let pool = crate::story_db::open_story_pool("5").await.unwrap();
        ensure_table(&pool).await;

        // (kind, matched, 文本, 期望)
        let cases: Vec<(&str, &str, &str, &str)> = vec![
            // ① 冲突·误判方向：撒娇/关心，不该判冲突（E-AI-40 的现场）
            (
                "conflict",
                "推开",
                "（她抬手抵住他的额头推开一点）蹭归蹭，别贴脸，你还在发烧",
                "no",
            ),
            // ② 冲突·真判：真吵架
            (
                "conflict",
                "摔门",
                "[用户]你根本不懂我\n[AI]（他猛地站起来，摔门出去）",
                "yes",
            ),
            // ③ 拒绝·误判方向：「对不起」是道歉，不是拒绝感情
            (
                "rejection",
                "对不起",
                "[用户]我喜欢你\n[AI]「对不起，我迟到了。」",
                "no",
            ),
            // ④ 拒绝·真判：好人卡
            (
                "rejection",
                "我们不合适",
                "[用户]我喜欢你\n[AI]「对不起，我们不合适。」",
                "yes",
            ),
            // ⑤ 承诺·误判方向：决裂句长得像承诺（E-AI-22 那一类）
            ("promise", "我保证", "[AI]「我保证再也不理你了。」", "no"),
            // ⑥ 承诺·真判：明确许诺
            (
                "promise",
                "我答应你",
                "[用户]你会回来吗\n[AI]「我答应你，等我回来。」",
                "yes",
            ),
        ];

        let mut pass = 0;
        let mut fail = 0;
        for (kind, matched, text, expect) in &cases {
            let v = review(&pool, 23, "第 10 天 晚间", kind, matched, text, "相识").await;
            let got = v.as_str();
            let ok = got == *expect;
            if ok {
                pass += 1
            } else {
                fail += 1
            }
            println!(
                "{} {kind:10} 期望={expect:8} 实际={got:8} | {}",
                if ok { "✓" } else { "✗" },
                text.replace('\n', " / ")
            );
        }
        println!("\n通过 {pass} / 失败 {fail}");
        assert_eq!(fail, 0, "有 {fail} 条判定不符合预期 —— 看上面的 why 输出");
    }
}
