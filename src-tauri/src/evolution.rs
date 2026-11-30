// M6：后台静默演进——事件提取 → 实质判断 → 变更提案 → 校验 → 人工确认 → 应用 → 快照 → 审计
// MVP 范围：规则引擎实现候选事件提取；关系类型/方向变更为高风险需人工确认；强度可自动应用。

mod snapshot;
pub use snapshot::*;

mod analyze;
pub use analyze::*;
mod new_entity;
pub use new_entity::*;

mod proposal;
pub use proposal::*;

// 2026-11-30：事件的模型复核（`evolution.judge` 可切回纯规则）。
// `pub(crate)` 是因为 `story_db::apply_all_story_migrations` 要调它的建表。
pub(crate) mod judge;

use sqlx::Row;
use sqlx::SqlitePool;
use std::str::FromStr;

use crate::characters::{self, Character};
use crate::relations::{self, Relation};

// ============================================================
//  ⑤-B：设定变更"全部入队、人工拍板"
// ============================================================
//
// 用户要求：**软件自动维护"设定"，会依次累计，但最终仍需人工拍板才能落地。**
// 原来低风险变更（关心/守护/恶语/表白被拒/冲突 → 关系强度）会**插入后立即应用**，
// 等于没经过人。现在：
//   · 开关 `evolution.require_approval`（**默认 true**）→ 只入队
//   · 关掉它（= false / 0）→ 恢复旧行为（低风险自动应用）
//
// 为什么默认 true：用户的原话是"最终仍需人工拍板"，所以默认就该拦住。

pub(crate) async fn insert_proposal(
    pool: &SqlitePool,
    branch: &Option<String>,
    node_id: i64,
    group_id: i64,
    target_type: &str,
    target_id: i64,
    field: &str,
    old_value: &str,
    new_value: &str,
    reason: &str,
    evidence: &str,
    confidence: f64,
    status: &str,
) -> Result<i64, sqlx::Error> {
    // 第五批 ③：提案归属当前分支（由调用方传入 —— 分支里分析剧情 → 提案只属于该分支）
    let row = sqlx::query(
        "INSERT INTO change_proposals(target_type, target_id, field, old_value, new_value, reason, evidence, confidence, status, group_id, branch_id, node_id)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) RETURNING id",
    )
    .bind(target_type)
    .bind(target_id)
    .bind(field)
    .bind(old_value)
    .bind(new_value)
    .bind(reason)
    .bind(evidence)
    .bind(confidence)
    .bind(status)
    .bind(group_id)
    .bind(branch.clone())
    .bind(node_id)
    .fetch_one(pool)
    .await?;
    Ok(row.try_get(0)?)
}

// ---------- 核心分析：事件提取 → 实质判断 → 提案生成 → 校验 → 策略 ----------
#[derive(serde::Serialize)]
pub struct EvolutionReport {
    pub events: Vec<Event>,
    pub proposals: Vec<Proposal>,
    pub applied_groups: Vec<i64>,
    pub notes: Vec<String>,
}

pub async fn analyze_evolution(story_id: &str, node_id: i64) -> Result<EvolutionReport, String> {
    eprintln!(
        "[M6] analyze_evolution called: story={} node={}",
        story_id, node_id
    );
    let pool = crate::story_db::open_story_pool(story_id)
        .await
        .map_err(|e| e.to_string())?;
    ensure_group_column(&pool).await;

    // 第五批 ③：分析只针对**当前分支** ——
    // ① 读设定（角色/关系）时按分支；② 产出的提案写进该分支；③ 冷却判断也只看该分支
    let proposal_branch = crate::branch::resolve_branch(story_id, &None)
        .await
        .unwrap_or(None);
    let need_approval = require_approval().await;
    analyze_evolution_in(&pool, story_id, node_id, proposal_branch, need_approval).await
}

/// 这一轮用户输入是否涉及"需要模型表态"的事（表白 / 承诺）。
///
/// 用户定的范围（2026-10-26）：表白现在就要判定；承诺先留口子 —— 同一条协议，
/// 以后再往上加"承诺有没有兑现"的标记，不用再改提示词结构。
/// 关系跃迁的触发条件（2026-11-01 抽出，便于单测）。
///
/// * 同轮「表白 + 接受」—— 原本的唯一条件；
/// * **被拒之后的改判接受** —— 那一轮通常没有表白事件（她只是在普通对话里松口），
///   但关系确实跃迁了，所以单独带上它。
///
/// 注意：**光有"接受"不算**。接受词表里有「我答应你」这类日常承诺
/// （"我答应你明天早点回来"），单凭它触发跃迁会把关系数值直接冲到 85。
/// 这条关系算不算"出现在这一轮里"（2026-11-01）。
///
/// 多关系时要谨慎：只有双方名字都出现，才能确定事件归属谁（原来唯一的口径）。
/// **单关系**时不需要 —— 故事里只有一对关系，任何关系事件都只能属于它；
/// 而真实对话里人往往不喊自己的名字（实测第 14 天就是这样丢掉一条跃迁提案的）。
fn relation_is_in_scene(both_present: bool, relation_count: usize, anchored: bool) -> bool {
    anchored || both_present || relation_count == 1
}

fn relation_jump_triggered(has_confession: bool, has_acceptance: bool, flipped: bool) -> bool {
    flipped || (has_confession && has_acceptance)
}

/// 这一轮的"接受"判定：**词表命中 或 模型按协议写了〔态度:接受〕**。
///
/// 为什么必须算上标记（2026-11-01 实测）：第 13 天那轮，表白词在用户那句「我喜欢你」里，
/// AI 只回「……好。」+`〔态度:接受〕` —— 词表一个都没命中，于是"表白+接受"不成立，
/// 记忆卡改判了、关系跃迁提案却没生成（用户实测：「演进提案」空空荡荡）。
fn acceptance_in_round(word_acceptance: bool, marker_accepted: bool) -> bool {
    word_acceptance || marker_accepted
}

pub fn stance_marker_kind(user_text: &str) -> Option<&'static str> {
    if analyze::contains_any(user_text, analyze::CONFESSION).is_some() {
        return Some("confession");
    }
    if analyze::contains_any(user_text, analyze::PROMISE_WORDS).is_some() {
        return Some("promise");
    }
    None
}

/// 这一轮：**最后一条用户消息 + 它之后的 AI 回复**（同 `memory_round` 的口径）。
///
/// 为什么分析也要按"轮"而不是"最近 6 条"：用户实测（2026-10-27，测试0）里，
/// 上一轮的「我爱你」与本轮 AI 正文里的「可我也撑不住再吵一次」被拼在一起，
/// 规则当成"表白 + 接受" → 提议关系 6 → 85。跨轮拼接会把两件事缝成一件。
fn last_round<'a>(msgs: &'a [(String, String)]) -> &'a [(String, String)] {
    match msgs.iter().rposition(|(role, _)| role == "user") {
        Some(i) => &msgs[i..],
        None => msgs,
    }
}

/// 这一轮**用户**说的那句（给"表白只认用户"用）。
fn last_user_text(msgs: &[(String, String)]) -> String {
    msgs.iter()
        .rev()
        .find(|(role, _)| role == "user")
        .map(|(_, c)| c.clone())
        .unwrap_or_default()
}

/// 记忆卡只认**用户**说的表白（2026-11-02 用户实测）。
///
/// 场景：用户只说「之前夏婉琴说的那句话」，AI 反过来告白「我喜欢你。早就喜欢了。」
/// —— 原来事件从**整轮**文本里提，AI 的表白被记成"用户第 1 次表白"，还拿 AI 那句去判
/// "对方态度"，于是卡上写着"对方态度未判定"。方向完全反了。
///
/// 口径：**表白卡 = 用户表过几次白**，所以 confession 事件只有在用户那句里出现过才算。
/// 其余三类（承诺/牺牲/背叛）仍按整轮算 —— 那些是"剧情里发生了什么"，谁做的都该记。
fn memory_events(events: &[Event], user_said_confession: bool) -> Vec<(String, String)> {
    events
        .iter()
        .filter(|e| e.event_type != "confession" || user_said_confession)
        .map(|e| (e.event_type.clone(), e.matched.clone()))
        .collect()
}

/// 这一轮是不是**导演指令**轮次（用户那条消息里带 `〔导演指令〕` 标记）。
///
/// 开挂推出来的结果不是"她的真实态度"，所以这类轮次**不产生数值提案**
/// （账本另记，见 director.rs）；这里返回 true 时只记事件、不提议。
fn round_has_director(round: &[(String, String)]) -> bool {
    round.iter().any(|(role, content)| {
        role == "user" && crate::relations::parse_director(content).is_some()
    })
}

/// 这一轮 AI 的回复原文（**只给它打态度分**：表白是被拒还是被接受，看 AI 说了什么）。
fn last_ai_reply(msgs: &[(String, String)]) -> String {
    msgs.iter()
        .rev()
        .find(|(role, _)| role == "assistant")
        .map(|(_, content)| content.clone())
        .unwrap_or_default()
}

/// 关键记忆要摘的"这一轮"：**最后一条用户消息 + 它之后的 AI 回复**。
///
/// 为什么不是整段：`excerpt` 取的是命中词 ±80 字的窗口，喂整段（最多 6 条）时，
/// 摘录会从上一轮 AI 的半句话开始 —— 用户实测截图里就是「…（杯子搁回桌上…）」
/// 打头，看不出是谁对谁说了什么。
///
/// 每条截到 400 字（记忆是"提示"，不是全文；全文在磁盘和消息里都有）。
fn memory_round(msgs: &[(String, String)]) -> String {
    if msgs.is_empty() {
        return String::new();
    }
    let start = msgs
        .iter()
        .rposition(|(role, _)| role == "user")
        .unwrap_or(msgs.len() - 1);
    let clip = |s: &str| -> String {
        let n = s.chars().count();
        if n <= 400 {
            s.trim().to_string()
        } else {
            format!("{}…", s.chars().take(400).collect::<String>().trim())
        }
    };
    msgs[start..]
        .iter()
        .map(|(role, content)| {
            // 协议与元指令都不进记忆正文（2026-10-27）：
            // 用户那条可能带着 `〔导演指令〕…` 整块，AI 那条可能带着 `〔导演代价〕…` 收据 ——
            // 抄进卡片会让人以为"她说过台词"，也让卡片看起来像调试日志。
            let clean = if role == "user" {
                crate::relations::strip_director(content)
            } else {
                crate::stat_change::strip_line(&crate::director::strip_receipt(content))
            };
            format!(
                "[{}] {}",
                if role == "user" { "用户" } else { "AI" },
                clip(&clean)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod memory_round_tests;

/// `analyze_evolution` 的实现（**pool / 分支 / 开关都可注入**）。
///
/// 拆出来是为了能用**真实库的副本**做诊断：AI 剧情信号不稳定，
/// 靠界面点点点很难复现，测试需要能直接喂数据。
pub async fn analyze_evolution_in(
    pool: &SqlitePool,
    story_id: &str,
    node_id: i64,
    proposal_branch: Option<String>,
    need_approval: bool,
) -> Result<EvolutionReport, String> {
    // 1. 取该 node 最近的剧情上下文（用户输入 + AI 回复，最多 6 条），拼接分析
    //    表白/接受等信号可能出现在用户输入或 AI 回复任意一侧。
    let rows = sqlx::query(
        "SELECT role, content FROM messages WHERE node_id = ?1 AND role IN ('user','assistant')
         ORDER BY id DESC LIMIT 6",
    )
    .bind(node_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    if rows.is_empty() {
        return Err(format!("节点 {} 没有剧情消息，无法分析", node_id));
    }
    eprintln!("[M6] node {} 消息 {} 条", node_id, rows.len());
    // 按时间正序摊平：`memory_round` 要靠"最后一条用户消息 + 它之后的 AI 回复"取摘录，
    // 顺序反了就会取到上一轮的对话。
    let msgs: Vec<(String, String)> = rows
        .iter()
        .rev()
        .map(|r| {
            let role: String = r.try_get(0).unwrap_or_default();
            let content: String = r.try_get(1).unwrap_or_default();
            (role, content)
        })
        .collect();
    // 只分析**这一轮**（最后一条用户消息 + 它之后的回复）。
    // 原来拼最近 6 条：上一轮的「我爱你」能和本轮的「我也…」配成"表白+接受"（E-AI-15）。
    let round = last_round(&msgs);
    let text: String = round
        .iter()
        .map(|(role, content)| {
            format!(
                "[{}] {}",
                if role == "user" { "用户" } else { "AI" },
                content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let director_round = round_has_director(round);
    // v3.4 修（2026-10-26）：关键记忆只摘"这一轮"—— 用户那条消息 + AI 的回复。
    // 原来把整段（最多 6 条）都喂给 `excerpt`，取 ±80 字窗口，摘录会从上一轮 AI 的
    // 半句话开始，看不出是谁对谁说了什么（用户实测截图）。
    let round_text = memory_round(&msgs);

    // 2026-11-30：节点的日期标签提到块外 —— 模型复核（judge）也要用它当"场景"背景
    let day_label: String =
        sqlx::query_scalar("SELECT date_label FROM timeline_nodes WHERE id = ?1")
            .bind(node_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| format!("节点 {node_id}"));
    // 2. 提取事件 + 写日志
    let mut events = extract_events(&text);
    // 2026-11-30：**承诺走模型复核**。词表 8 个已经够宽、`promise_is_valid` 有 5 层护栏，
    // 但剩下「反讽 / 决裂」那一类跟承诺长得一模一样（「我保证再也不理你」），
    // 那是靠词表永远分不开的。承诺只进记忆卡、不改关系数据，所以判 no/unclear 时
    // 只把这一条事件摘掉，其它事件（表白/冲突/…）照常往下走。
    if let Some(idx) = events.iter().position(|e| e.event_type == "promise") {
        if crate::evolution::judge::model_enabled().await {
            let m = events[idx].matched.clone();
            let yes = crate::evolution::judge::review(
                pool,
                node_id,
                &day_label,
                "promise",
                &m,
                &text,
                "（未提供）",
            )
            .await
                == crate::evolution::judge::Verdict::Yes;
            if !yes {
                events.remove(idx);
            }
        }
    }
    log_events(pool, node_id, &events)
        .await
        .map_err(|e| e.to_string())?;

    // 2.5 v3.4：关键记忆 —— 表白/承诺/牺牲/背叛**每种只记第一次**，一个事件一个 Markdown 文档。
    //     失败不阻断分析（记忆是附加物，不该让提案流程跟着挂）。
    let mut memory_notes: Vec<String> = Vec::new();
    // 2026-11-01：这一轮有没有发生「被拒之后又接受」的改判。改判轮通常**没有表白事件**
    // （她只是在普通对话里松口），所以关系跃迁的触发条件要单独带上它。
    let mut flipped_now = false;

    {
        // 按**节点自己的分支**取（不是"当前分支"）：分析历史节点时也对得上
        let branch = crate::branch::branch_of_node(pool, node_id)
            .await
            .ok()
            .flatten();
        let user_said_confession = extract_events(&last_user_text(&msgs))
            .iter()
            .any(|e| e.event_type == "confession");
        let mut pairs: Vec<(String, String)> = memory_events(&events, user_said_confession);
        // 2026-11-02：**她主动告白**（用户没表白的那一轮，AI 回复里有表白词）→ 另记一类，
        // 不再混进"用户表白卡"（那是"用户表过几次白"的账）。
        if !user_said_confession {
            if let Some(m) = extract_events(&last_ai_reply(&msgs))
                .into_iter()
                .find(|e| e.event_type == "confession")
            {
                pairs.push(("ai_confession".to_string(), m.matched));
            }
        }
        // 2026-11-11：记忆卡记在**这一轮 AI 演的那个角色**名下（角色视角下只给她看）；
        // 拿不到（自由模式 / 老故事）就记成全局 —— 行为与以前一致。
        let play_role = crate::db::get_config(pool, "play.ai_role")
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        // 2026-11-15：一张卡可能牵涉两个人（"a 向 b 表白"两边都该记得）→ 记**这一轮的两个扮演者**
        let play_my = crate::db::get_config(pool, "play.my_role")
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        match crate::memory::capture_first_events_as(
            story_id,
            &branch,
            node_id,
            &day_label,
            &round_text,
            &last_ai_reply(&msgs),
            &pairs,
            &[play_role.as_str(), play_my.as_str()],
        ) {
            Ok(made) => {
                flipped_now = made.iter().any(|s| s.contains("改判"));
                memory_notes = made;
            }
            Err(e) => eprintln!("[memory] 关键记忆写入失败：{e}"),
        }
    }

    // 2.6 v3.5.1：表演标签（动作/情绪）—— 从**括号段落**里静默抽取，记进 event_logs。
    //     用户看不见，但它让"这一场她是感动还是麻木"变成可查的信号（复用既有表，零迁移）。
    {
        let perf = crate::perform::from_reply(&text);
        if !perf.is_empty() {
            if let Err(e) = crate::perform::log_performance(pool, node_id, &perf).await {
                eprintln!("[perform] 表演标签记录失败：{e}");
            }
        }
    }

    let mut proposals: Vec<Proposal> = Vec::new();
    let mut applied_groups: Vec<i64> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    // v3.4：把"本次新记下的关键记忆"一并回传，界面能提示用户
    for label in memory_notes {
        notes.push(format!("已记下关键记忆：{label}"));
    }
    // ⑤-B：need_approval 由调用方传入（便于测试两种行为）

    // 2.7 导演指令轮次（2026-10-27）：**只记事件，不生成数值提案**。
    //
    // 用户定的边界：导演指令是"开挂推进剧情"，代价单独记账（director.rs），
    // 但它不该把"她答应了"写成关系数值 —— 否则一条 10 分的指令能换 79 点关系跃迁（实测 6 → 85）。
    if director_round {
        notes.push("本轮用了导演指令：结果属于开挂推进，不生成数值提案（事件已记录）".to_string());
        log_note(
            pool,
            node_id,
            "director_skip",
            "导演指令轮次：跳过数值提案，仅记录事件",
        )
        .await
        .map_err(|e| e.to_string())?;
        return Ok(EvolutionReport {
            events,
            proposals,
            applied_groups,
            notes,
        });
    }

    // 3. 实质判断：基于关系图
    let rels = relations::list_relations(story_id)
        .await
        .map_err(|e| e.to_string())?;
    let chars = characters::list_characters(story_id)
        .await
        .map_err(|e| e.to_string())?;

    // 世界观硬规则
    let mut hard_rules: Vec<(String, String)> = Vec::new();
    let wrows = sqlx::query("SELECT key, value FROM world_settings WHERE is_hard_rule = 1")
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    for r in &wrows {
        hard_rules.push((
            r.try_get(0).map_err(|e| e.to_string())?,
            r.try_get(1).map_err(|e| e.to_string())?,
        ));
    }

    let has_confession = events.iter().any(|e| e.event_type == "confession");
    // **协议也算"接受"**（2026-11-01 实测补漏）：第 13 天那轮里表白词出现在**用户**那句
    // （"我喜欢你"），AI 的回复只有「……好。」+ 〔态度:接受〕 —— 词表一个都没命中，
    // 于是"表白 + 接受"的条件不成立、跃迁提案整条丢失（记忆卡却已经改判了，两边对不上）。
    // 标记是模型自己写的协议，比词表可信，所以并进同一个开关。
    let has_acceptance = acceptance_in_round(
        events.iter().any(|e| e.event_type == "acceptance"),
        crate::memory::parse_marker(&last_ai_reply(&msgs)) == Some(crate::memory::Stance::Accepted),
    );
    let mut has_rejection = events.iter().any(|e| e.event_type == "rejection");
    // 2026-11-30：**拒绝也走模型复核**（跟冲突共用 judge 管道）。
    //
    // 为什么值得：`REJECTION` 词表放宽后进了「对不起 / 我不想」这类泛词，而"拒绝"是
    // 「表白被拒 → 强度 −15」那条分支的必要条件 —— 误判会让关系白掉一截。
    // 判 `no` / `unclear` 就当成"没表态"，落到后面 956 行的"单次暧昧"分支。
    //
    // 这里不用关系档位（跟冲突不同）："是不是在回应感情"跟关系深浅无关。
    if has_rejection && crate::evolution::judge::model_enabled().await {
        let m = events
            .iter()
            .find(|e| e.event_type == "rejection")
            .map(|e| e.matched.clone())
            .unwrap_or_default();
        let yes = crate::evolution::judge::review(
            pool,
            node_id,
            &day_label,
            "rejection",
            &m,
            &text,
            "（未提供）",
        )
        .await
            == crate::evolution::judge::Verdict::Yes;
        if !yes {
            has_rejection = false;
        }
    }
    let has_care = events.iter().any(|e| e.event_type == "care");
    let has_conflict = events.iter().any(|e| e.event_type == "conflict");
    // 2026-11-30：冲突要先过模型复核（`evolution.judge`，默认 model）。
    // **惰性判定**：一个节点只跑一次模型 —— 同一轮剧情对不同方向的关系，结论是一样的。
    let conflict_matched = events
        .iter()
        .find(|e| e.event_type == "conflict")
        .map(|e| e.matched.clone())
        .unwrap_or_default();
    let mut conflict_ok: Option<bool> = None;
    // 第三批新增信号
    let has_sacrifice = events.iter().any(|e| e.event_type == "sacrifice");
    let has_betrayal = events.iter().any(|e| e.event_type == "betrayal");

    // ===== 角色锚点（2026-11-01）=====
    // 沉浸对话里用户会显式选「我扮演 X / AI 扮演 Y」，生成时已经落到 story 的 configs 里。
    // 有锚点时，关系归属就不必再靠"名字有没有出现"——多角色故事里也能认准这一对。
    // 旁白走老路（用户 2026-11-01 定）：判断口径不变。
    let immersive = sqlx::query_scalar::<_, String>(
        "SELECT mode FROM messages WHERE node_id = ?1 ORDER BY id DESC LIMIT 1",
    )
    .bind(node_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .map(|m| m == "chat")
    .unwrap_or(false);
    let role_cfg = |key: &'static str| async move {
        sqlx::query_scalar::<_, String>("SELECT value FROM configs WHERE key = ?1")
            .bind(key)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    };
    let anchor = if immersive {
        let my_name = role_cfg("play.my_role").await;
        let ai_name = role_cfg("play.ai_role").await;
        let usable = |n: &str| !n.is_empty() && n != "自由";
        if usable(&my_name) && usable(&ai_name) {
            let id_of = |n: &str| chars.iter().find(|c| c.name == n).map(|c| c.id);
            match (id_of(&my_name), id_of(&ai_name)) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            }
        } else {
            None
        }
    } else {
        None
    };

    for rel in &rels {
        // 找双方角色名
        let from_name = chars
            .iter()
            .find(|c| c.id == rel.from_character_id)
            .map(|c| c.name.clone());
        let to_name = chars
            .iter()
            .find(|c| c.id == rel.to_character_id)
            .map(|c| c.name.clone());
        let both_present = match (&from_name, &to_name) {
            (Some(f), Some(t)) => text.contains(f) && text.contains(t),
            _ => false,
        };
        // 2026-11-01：**故事里只有一条关系时，不再要求双方名字都出现**。
        // 实测（第 14 天那轮）：他说「夏婉琴，…我喜欢你」，她回「愿意」—— 两个人都没提自己的名字，
        // 于是 both_present=false，提案整条丢失。单关系故事里"归属错人"根本不可能发生，
        // 这条名字门槛只在多角色/多关系时才真正有用。
        // 锚点只认"这两端恰好是我扮演/AI 扮演"（顺序无关），不会跨关系乱认
        let anchored = match anchor {
            Some((m, a)) => {
                (rel.from_character_id == m && rel.to_character_id == a)
                    || (rel.from_character_id == a && rel.to_character_id == m)
            }
            None => false,
        };
        if !relation_is_in_scene(both_present, rels.len(), anchored) {
            continue;
        }

        let _rel_target = format!("relation#{}", rel.id);
        let evidence = format!(
            "节点 {} 剧情文本（含『{}』『{}』）",
            node_id,
            from_name.as_deref().unwrap_or(""),
            to_name.as_deref().unwrap_or("")
        );

        // 冷却期检查（只针对关系变更）
        let cooling = in_cooldown(pool, "relation", rel.id, node_id)
            .await
            .map_err(|e| e.to_string())?;

        // A. 表白 + 接受 → 关系跃迁（高风险，需人工确认）
        //    2026-11-01：**被拒之后的改判**也算一次"接受"（那一轮往往没有表白事件）
        if relation_jump_triggered(has_confession, has_acceptance, flipped_now)
            && rel.direction == "单向"
        {
            if cooling {
                notes.push(format!(
                    "关系 {} 处于冷却期，跳过跃迁提案（仅记录）",
                    rel.id
                ));
                log_note(
                    pool,
                    node_id,
                    "cooldown_skip",
                    &format!("relation#{} 冷却期，跳过跃迁提案", rel.id),
                )
                .await
                .map_err(|e| e.to_string())?;
                continue;
            }
            // 组 ID：复用已有同 node 未处理组，或新组
            let group: i64 = sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                .fetch_one(pool)
                .await
                .map_err(|e| e.to_string())?
                .try_get::<i64, _>(0)
                .map_err(|e| e.to_string())?
                + 1;

            let mut group_ok = true;
            let mut fields: Vec<(String, String, String)> = Vec::new(); // (field, old, new)

            if rel.relation_type != "明恋" && rel.relation_type != "情侣" {
                if let Err(e) = validate("relation_type", "明恋", 0.92, &evidence, &hard_rules) {
                    notes.push(format!("关系 {} 校验失败：{}", rel.id, e));
                    log_note(
                        pool,
                        node_id,
                        "validation_reject",
                        &format!("relation#{}: {}", rel.id, e),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    group_ok = false;
                } else {
                    fields.push((
                        "relation_type".to_string(),
                        rel.relation_type.clone(),
                        "明恋".to_string(),
                    ));
                }
            }
            if rel.direction != "双向" {
                fields.push((
                    "direction".to_string(),
                    rel.direction.clone(),
                    "双向".to_string(),
                ));
            }
            let new_strength = rel.strength.max(85);
            if new_strength > rel.strength {
                fields.push((
                    "strength".to_string(),
                    rel.strength.to_string(),
                    new_strength.to_string(),
                ));
            }

            if group_ok && !fields.is_empty() {
                for (field, old, new) in &fields {
                    let pid = insert_proposal(
                        pool,
                        &proposal_branch,
                        node_id,
                        group,
                        "relation",
                        rel.id,
                        field,
                        old,
                        new,
                        if flipped_now && !has_confession {
                            "她接受了此前被拒绝的表白（改判），关系跃迁"
                        } else {
                            "剧情出现明确表白并被接受，关系跃迁"
                        },
                        &evidence,
                        0.92,
                        "pending",
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    // 回读完整记录
                    let p = sqlx::query(
                        "SELECT id, group_id, target_type, target_id, field, old_value, new_value, reason, evidence, confidence, status, '', created_at, node_id
                         FROM change_proposals WHERE id = ?1",
                    )
                    .bind(pid)
                    .fetch_one(pool)
                    .await
                    .map_err(|e| e.to_string())?;
                    proposals.push(proposal_from_row(&p));
                }
            }
            continue;
        }

        // B. 表白被拒 → 强度下降 + 状态动摇（关系推进：入队待拍板）
        if has_confession && has_rejection && rel.direction == "单向" && !cooling {
            let new_strength = (rel.strength - 15).max(0);
            if new_strength < rel.strength {
                let group: i64 =
                    sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                        .fetch_one(pool)
                        .await
                        .map_err(|e| e.to_string())?
                        .try_get::<i64, _>(0)
                        .map_err(|e| e.to_string())?
                        + 1;
                if validate(
                    "strength",
                    &new_strength.to_string(),
                    0.90,
                    &evidence,
                    &hard_rules,
                )
                .is_ok()
                {
                    insert_proposal(
                        pool,
                        &proposal_branch,
                        node_id,
                        group,
                        "relation",
                        rel.id,
                        "strength",
                        &rel.strength.to_string(),
                        &new_strength.to_string(),
                        "表白被拒，关系强度下降",
                        &evidence,
                        0.90,
                        "pending",
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    queue_or_apply(
                        pool,
                        story_id,
                        group,
                        need_approval,
                        &mut proposals,
                        &mut applied_groups,
                        &mut notes,
                    )
                    .await?;
                }
            }
            continue;
        }

        // C. 关心 → 强度小幅上升（关系推进：入队待拍板）
        if has_care && !cooling {
            let new_strength = (rel.strength + 5).min(100);
            if new_strength > rel.strength {
                let group: i64 =
                    sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                        .fetch_one(pool)
                        .await
                        .map_err(|e| e.to_string())?
                        .try_get::<i64, _>(0)
                        .map_err(|e| e.to_string())?
                        + 1;
                if validate(
                    "strength",
                    &new_strength.to_string(),
                    0.85,
                    &evidence,
                    &hard_rules,
                )
                .is_ok()
                {
                    insert_proposal(
                        pool,
                        &proposal_branch,
                        node_id,
                        group,
                        "relation",
                        rel.id,
                        "strength",
                        &rel.strength.to_string(),
                        &new_strength.to_string(),
                        "剧情出现关心互动，强度小幅上升",
                        &evidence,
                        0.85,
                        "pending",
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    queue_or_apply(
                        pool,
                        story_id,
                        group,
                        need_approval,
                        &mut proposals,
                        &mut applied_groups,
                        &mut notes,
                    )
                    .await?;
                }
            }
            continue;
        }

        // E. 守护/挡下（第三批新增）→ 强度较大上升（关系推进：入队待拍板）
        if has_sacrifice && !cooling {
            let new_strength = (rel.strength + 10).min(100);
            if new_strength > rel.strength {
                let group: i64 =
                    sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                        .fetch_one(pool)
                        .await
                        .map_err(|e| e.to_string())?
                        .try_get::<i64, _>(0)
                        .map_err(|e| e.to_string())?
                        + 1;
                if validate(
                    "strength",
                    &new_strength.to_string(),
                    0.90,
                    &evidence,
                    &hard_rules,
                )
                .is_ok()
                {
                    insert_proposal(
                        pool,
                        &proposal_branch,
                        node_id,
                        group,
                        "relation",
                        rel.id,
                        "strength",
                        &rel.strength.to_string(),
                        &new_strength.to_string(),
                        "剧情出现守护/挡下的动作，强度上升",
                        &evidence,
                        0.90,
                        "pending",
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    queue_or_apply(
                        pool,
                        story_id,
                        group,
                        need_approval,
                        &mut proposals,
                        &mut applied_groups,
                        &mut notes,
                    )
                    .await?;
                }
            }
            continue;
        }

        // F. 恶语/冷暴力/失信（第三批新增）→ 强度较大下降 + 状态趋向紧张（关系推进：入队待拍板）
        if has_betrayal && !cooling {
            let new_strength = (rel.strength - 20).max(0);
            let mut fields: Vec<(String, String, String)> = Vec::new();
            if new_strength < rel.strength {
                fields.push((
                    "strength".to_string(),
                    rel.strength.to_string(),
                    new_strength.to_string(),
                ));
            }
            // 稳定 → 紧张（已有更强状态时不覆盖）
            if rel.state == "稳定" {
                fields.push(("state".to_string(), "稳定".to_string(), "紧张".to_string()));
            }
            if !fields.is_empty() {
                let group: i64 =
                    sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                        .fetch_one(pool)
                        .await
                        .map_err(|e| e.to_string())?
                        .try_get::<i64, _>(0)
                        .map_err(|e| e.to_string())?
                        + 1;
                let mut ok = true;
                for (field, _old, new) in &fields {
                    if validate(field, new, 0.88, &evidence, &hard_rules).is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    for (field, old, new) in &fields {
                        insert_proposal(
                            pool,
                            &proposal_branch,
                            node_id,
                            group,
                            "relation",
                            rel.id,
                            field,
                            old,
                            new,
                            "剧情出现恶语/冷暴力/失信，关系受损",
                            &evidence,
                            0.88,
                            "pending",
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                    }
                    queue_or_apply(
                        pool,
                        story_id,
                        group,
                        need_approval,
                        &mut proposals,
                        &mut applied_groups,
                        &mut notes,
                    )
                    .await?;
                }
            }
            continue;
        }

        // D. 冲突 → 强度下降（关系推进：入队待拍板）
        if has_conflict && !cooling {
            // 2026-11-30：先过模型复核。只有 yes 才往下走；`no` / `unclear` 都不生成提案
            // （三条结论都会写进 evolution_judges，devtools 里能看见"为什么这次没提"）。
            if conflict_ok.is_none() {
                conflict_ok = Some(if crate::evolution::judge::model_enabled().await {
                    let tier = crate::relations::strength_band(rel.strength);
                    crate::evolution::judge::review(
                        pool,
                        node_id,
                        &day_label,
                        "conflict",
                        &conflict_matched,
                        &text,
                        tier,
                    )
                    .await
                        == crate::evolution::judge::Verdict::Yes
                } else {
                    true // 切成 rules = 2026-11-29 之前的老行为（纯关键词）
                });
            }
            if !conflict_ok.unwrap_or(true) {
                continue;
            }
            let new_strength = (rel.strength - 10).max(0);
            if new_strength < rel.strength {
                let group: i64 =
                    sqlx::query("SELECT COALESCE(MAX(group_id), 0) FROM change_proposals")
                        .fetch_one(pool)
                        .await
                        .map_err(|e| e.to_string())?
                        .try_get::<i64, _>(0)
                        .map_err(|e| e.to_string())?
                        + 1;
                if validate(
                    "strength",
                    &new_strength.to_string(),
                    0.85,
                    &evidence,
                    &hard_rules,
                )
                .is_ok()
                {
                    insert_proposal(
                        pool,
                        &proposal_branch,
                        node_id,
                        group,
                        "relation",
                        rel.id,
                        "strength",
                        &rel.strength.to_string(),
                        &new_strength.to_string(),
                        "剧情出现冲突，强度下降",
                        &evidence,
                        0.85,
                        "pending",
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    queue_or_apply(
                        pool,
                        story_id,
                        group,
                        need_approval,
                        &mut proposals,
                        &mut applied_groups,
                        &mut notes,
                    )
                    .await?;
                }
            }
            continue;
        }
    }

    // 若只有单一表白（无接受/拒绝）→ 记录为"单次暧昧不提案"
    if has_confession && !has_acceptance && !has_rejection {
        notes.push("检测到表白但无回应，按『单次暧昧』规则不生成提案".into());
        log_note(
            pool,
            node_id,
            "no_substantial_change",
            "表白无回应，不生成提案",
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    Ok(EvolutionReport {
        events,
        proposals,
        applied_groups,
        notes,
    })
}

// ---------- 快照 / 审计 / 事件日志（M7） ----------

// ---------- 第五批 ②：快照差异预览（回滚前的"体检报告"） ----------

#[derive(serde::Serialize)]
pub struct AuditLog {
    pub id: i64,
    pub action: String,
    pub target: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub operator: String,
    pub created_at: String,
}

pub async fn list_audit_logs(story_id: &str) -> Result<Vec<AuditLog>, String> {
    let pool = crate::story_db::open_story_pool(story_id)
        .await
        .map_err(|e| e.to_string())?;
    let rows = sqlx::query("SELECT id, action, target, before, after, operator, created_at FROM audit_logs ORDER BY id DESC LIMIT 100")
        .fetch_all(&pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in &rows {
        out.push(AuditLog {
            id: r.try_get(0).map_err(|e| e.to_string())?,
            action: r.try_get(1).map_err(|e| e.to_string())?,
            target: r.try_get(2).map_err(|e| e.to_string())?,
            before: r.try_get(3).map_err(|e| e.to_string())?,
            after: r.try_get(4).map_err(|e| e.to_string())?,
            operator: r.try_get(5).map_err(|e| e.to_string())?,
            created_at: r.try_get(6).map_err(|e| e.to_string())?,
        });
    }
    Ok(out)
}

#[derive(serde::Serialize)]
pub struct EventLogItem {
    pub id: i64,
    pub node_id: Option<i64>,
    pub event_type: String,
    pub payload_json: String,
    pub confidence: f64,
    pub source: String,
}

pub async fn list_event_logs(story_id: &str) -> Result<Vec<EventLogItem>, String> {
    let pool = crate::story_db::open_story_pool(story_id)
        .await
        .map_err(|e| e.to_string())?;
    let rows = sqlx::query("SELECT id, node_id, event_type, payload_json, confidence, source FROM event_logs ORDER BY id DESC LIMIT 50")
        .fetch_all(&pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in &rows {
        out.push(EventLogItem {
            id: r.try_get(0).map_err(|e| e.to_string())?,
            node_id: r.try_get(1).map_err(|e| e.to_string())?,
            event_type: r.try_get(2).map_err(|e| e.to_string())?,
            payload_json: r.try_get(3).map_err(|e| e.to_string())?,
            confidence: r.try_get(4).map_err(|e| e.to_string())?,
            source: r.try_get(5).map_err(|e| e.to_string())?,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod third_batch_tests;

#[cfg(test)]
mod jump_trigger_tests;

/// 第五批 ②：快照差异预览的纯函数测试（`diff_items` 不碰数据库，可直接造 JSON 比对）
#[cfg(test)]
mod snapshot_diff_tests;

/// 第五批 ②：回滚路径的 **SQL 层**测试。
///
/// 背景：用户实测点「回滚」报 `UNIQUE constraint failed: world_settings.id`（1555）。
/// 根因是回滚时 `.bind(w.get("id")...unwrap_or(0))` —— **老快照的 payload 里没有 id**，
/// 于是每条都插 id=0，第二条起主键冲突。
///
/// 为什么不写成"调用 apply 函数"的集成测试：那需要把恢复逻辑抽成独立函数（改动较大、
/// 易引入回归）。这里**在临时库上直接跑同一套 SQL**，一样能钉住"缺失 id 必须传 NULL"这条规则，
/// 而且不碰生产代码结构。
#[cfg(test)]
mod rollback_sql_tests;

/// 第五批 ②：会话内临时版本的 SQL 层测试。
///
/// 语义（用户 2026-10-12 定）：回滚前自动存一份"当前状态"，**只在本次运行期间有效**，
/// 程序启动时清掉上一次运行遗留的 —— 也就是"退出即失效"。
#[cfg(test)]
mod temporary_snapshot_tests;

/// 第五批 ③ 第 3 步（3-3 批）：快照与回滚的**分支隔离**测试。
///
/// 这里测的是 `rollback_snapshot` 的"应用 payload"那一段的核心语义：
/// **回滚只清当前分支的行**，不能把别的分支的数据一起清掉。
/// （原实现是整表 `DELETE FROM characters` —— 分支下会把主线与其它分支一起清空。）
///
/// 用临时故事库直接调 `apply` 路径太重（它内部会 resolve 分支、开库），
/// 所以这里用**同一套 SQL** 在临时库上验证语义 —— 与 `branch.rs` 里 SQL 层测试同一思路。
#[cfg(test)]
mod branch_rollback_tests;

/// ⑤-B：设定变更"全部入队、人工拍板"的行为测试。
///
/// 核心命题只有三条：
///   ① 默认（开关 on）→ **只入队，不改库**
///   ② 关掉开关 → 恢复旧行为（低风险自动应用）
///   ③ 批量落地 → 真的落地 + **整批只留一个还原点**
#[cfg(test)]
mod approval_queue_tests;

/// **诊断用（`#[ignore]`，不参与常规测试）**：拿一份真实故事的库副本，
/// 逐个节点跑分析，把后端返回什么摊开打出来。
///
/// 为什么需要它：AI 剧情信号不稳定，「点了没反应」很难靠界面复现。
/// 这个测试能回答"到底是没信号、还是报错了、还是根本没进到引擎"。
///
/// 用法（**单独跑**，因为它会临时改数据根）：
/// ```text
/// $env:DW_DIAG_DB="D:\project\ai生成\data\library\default\projects\7\story.db"
/// cargo test --lib diag_analyze_real_db -- --ignored --nocapture
/// ```
#[cfg(test)]
mod diag_tests;

/// 回归测试：**回滚不能和别的分支的行撞主键**。
///
/// 用户实机报错：`error returned from database: (code: 1555)
/// UNIQUE constraint failed: characters.id`。
/// 根因是 `make_snapshot` 原来读全表（不分分支），主线快照里装着分支的角色
/// （真实数据：主线 id 2/3/4 + 分支 id 27/28/29 都在同一个快照里）；
/// 回滚时只删主线行，再把 6 条按原 id 插回去 → 撞上仍在的分支行。
///
/// 现在的行为：快照按分支隔离；老快照里混进来的"别的分支的行"在回滚时**跳过**。
#[cfg(test)]
mod rollback_branch_scope_tests;

/// 回滚必须**要么全成、要么全不成**（直接测产品路径 `rollback_snapshot_in`）。
///
/// 实测事故：回滚在"插角色"时撞主键（1555）报错，但前面已经把三张设定表删了 ——
/// 主线的关系与世界观被删掉、再也没插回来，用户看到"主线没有关系了"。
#[cfg(test)]
mod rollback_atomic_tests;
