// 从 `evolution.rs` 拆出的子模块（第二波「按内聚拆业务」）。
//
// `use super::*;` 让本文件看得见 `evolution.rs` 里的其余条目（子模块本来就能访问父模块私有项）。
// 搬过来的条目统一提到 `pub(super)`，父模块用 `use analyze::*;` 取回，
// 外部 `crate::evolution::xxx` 的调用路径**全部不变**。

use super::*;

// ---------- 事件信号词典 ----------
pub(super) const CONFESSION: &[&str] = &[
    "我喜欢你",
    "我爱你",
    "喜欢你很久",
    "做我女朋友",
    "做我男朋友",
    "跟我交往",
    "我们在一起吧",
    "向你表白",
    // 2026-11-02：「她主动表白」也要认，表白说法本来就多（加的是**明确表达心意**的说法，
    // 不收「我离不开你」这种可能是气话/依赖的）
    "我喜欢上你了",
    "我喜欢上你",
    "我早就喜欢上你",
];

/// 接受类短语。
///
/// **不许放两字词**（2026-10-27 实测）：原来表里有「我也」，于是
/// 「可我也撑不住再吵一次」被判成"接受"，配上上一轮的「我爱你」→ 提议关系 6 → 85。
/// 同理删掉了「我也是」（"我也是第一次来这儿"）。宁可漏判，也别误造一次关系跃迁。
pub(super) const ACCEPTANCE: &[&str] = &[
    "我也喜欢你",
    "我也喜欢",
    "我也爱你",
    "我也愿意",
    "我早就喜欢你",
    "我愿意",
    "当然愿意",
    "我答应你",
    "我答应",
    "我们在一起吧",
    "我们在一起",
    "早就是了",
];

pub(super) const REJECTION: &[&str] = &[
    // 明确的拒绝
    "我不喜欢你",
    "我拒绝你",
    "我们还是朋友吧",
    "我们还是朋友",
    "我们做朋友吧",
    // 2026-11-30：**扩词**。原表只有上面 5 个，而现实里的拒绝几乎都长在下面这些形态里 ——
    // 漏掉的后果不是"少一条记忆"，而是 `evolution.rs` 里「表白被拒 → 强度 −15」那条分支
    // 不成立，**被拒被当成"没回应"，关系一动不动**。
    //
    // 分工与 CONFLICT 一致：词表**宁滥勿缺**（召回优先），误判由 `rejection_is_valid`
    // 的本地护栏 + 模型复核（`judge.rs`）拦。
    "我们不合适",
    "你是个好人", // 经典好人卡
    "对不起",     // 泛词：靠「必须有表白」这个 gate + 模型兜
    "别这样",
    "算了吧",
    "不可能的",
    "现在不想",
    "我不想",
];

pub(super) const CARE: &[&str] = &["关心", "递伞", "挡雨", "照顾", "扶住", "担心你", "心疼"];

pub(super) const CONFLICT: &[&str] = &[
    "争吵",
    "吵架",
    "冷战",
    // 2026-11-30：**加回「推开」+ 补一批宽词**。
    // 11-29 删它是因当时**没有兜底**（纯关键词必误判）；现在 ModelJudge 会复核，
    // 分工改成：**词表宁滥勿缺（召回优先）、模型宁缺勿滥（精确优先）**。
    // 漏掉的代价比误判大 —— 误判会被模型拦下，漏了模型连机会都没有。
    "推开",
    "不理她",
    "不理他",
    "生气", // 比「生气地说」宽：单说"我生气"也是张力现场（2026-11-30 实测漏判）
    "翻脸",
    "冷脸",
    "甩脸",
    "摔门",
];

// ===== 第三批新增信号（2026-10-11）=====
// 设计原则：**只加不会误判的强信号** —— 都是明确的剧情动作，避免"关心/照顾"这类泛词导致提案泛滥。
// 各信号用途见 analyze_evolution：
//   promise   → 一次明确的承诺/约定：只记事件，不自动改动数值
//   sacrifice → 为对方挡下/站出来：关系强度较大上升
//   betrayal  → 恶语、冷暴力、失信：关系强度较大下降 + 状态趋向紧张
pub(super) const PROMISE_WORDS: &[&str] = &[
    "我答应你",
    "我保证",
    "我发誓",
    "我会一直",
    "我永远",
    "等你回来",
    "说到做到",
    "放心交给我",
];

pub(super) const SACRIFICE_WORDS: &[&str] = &[
    "挡在她身前",
    "挡在他身前",
    "挡在身前",
    "护住她",
    "护住他",
    "替她挨",
    "替他挨",
    "挺身而出",
    "护在身后",
];

pub(super) const BETRAYAL_WORDS: &[&str] = &[
    "恶语",
    "冷暴力",
    "失信",
    "骗了她",
    "骗了他",
    "背叛",
    "说出很难听",
    "翻脸",
];

pub(super) const COOLDOWN_DAYS: i64 = 3;

/// 确保 change_proposals 有 group_id / note 列（老库迁移；新库建表时已带）。
pub(super) async fn ensure_group_column(pool: &SqlitePool) {
    let _ = sqlx::query("ALTER TABLE change_proposals ADD COLUMN group_id INTEGER")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE change_proposals ADD COLUMN note TEXT NOT NULL DEFAULT ''")
        .execute(pool)
        .await;
}

// ---------- 候选事件 ----------
#[derive(serde::Serialize, Clone, Debug)]
pub struct Event {
    pub event_type: String, // confession / acceptance / rejection / care / conflict
    pub matched: String,
    pub confidence: f64,
}

pub(super) fn contains_any(text: &str, words: &[&str]) -> Option<String> {
    for w in words {
        if text.contains(w) {
            return Some(w.to_string());
        }
    }
    None
}

/// 承诺判定 v2（2026-10-30 用户定 A 方案）：在原有词表上**加四道排除**。
///
/// 为什么：原来只是子串命中，于是"我保证你会后悔"（威胁）、"我不保证"（否定）、
/// "如果你答应我"（条件句）、"他答应过"（转述）都会被记成她的承诺。
pub(super) fn promise_is_valid(text: &str, matched: &str) -> bool {
    let Some(pos) = text.find(matched) else {
        return false;
    };
    let before = &text[..pos];
    let after = &text[pos + matched.len()..];
    // 命中词前 8 个字
    let head: String = before
        .chars()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let tail: String = after.chars().take(30).collect();
    // ① 否定：不保证 / 没答应 / 别发誓
    if ["不", "没", "未", "别"].iter().any(|w| head.contains(w)) {
        return false;
    }
    // ② 威胁：否则 / 后悔 / 代价 / 杀 / 打死 / 毁
    if ["否则", "不然", "后悔", "代价", "杀", "打死", "毁"]
        .iter()
        .any(|w| tail.contains(w))
    {
        return false;
    }
    // ③ 转述：他说 / 她说 / 你答应过
    if ["他说", "她说", "你答应", "他答应", "她答应"]
        .iter()
        .any(|w| head.contains(w))
    {
        return false;
    }
    // ④ 回忆/追问（2026-10-31 用户实测）：「你还记得我答应你的事吗」是在**问记不记得**，
    // 不是在承诺 —— 这类句子在剧情里很常见（翻旧账、试探），不能记成新的承诺。
    if ["记得", "忘了", "忘没忘", "说过", "提过"]
        .iter()
        .any(|w| head.contains(w))
    {
        return false;
    }
    // ⑤ 条件句：整句以 如果/要是/假如/除非 开头
    let seg = before
        .rsplit(['。', '！', '？', '\n'])
        .next()
        .unwrap_or("")
        .trim_start();
    if ["如果", "要是", "假如", "除非"]
        .iter()
        .any(|w| strip_speaker(seg).starts_with(w))
    {
        return false;
    }
    true
}

/// 去掉消息拼接时的 `[用户] ` / `[AI] ` 前缀。
///
/// 为什么需要：`analyze_evolution_in` 把这一轮拼成 `[用户] …\n\n[AI] …` 再交给规则引擎，
/// 于是"整句以 如果/要是 开头"这类检查会被前缀兜住、**永远不成立**
/// —— 2026-11-30 写拒绝测试时才发现，`promise_is_valid` 的条件句检查一直是坏的。
fn strip_speaker(seg: &str) -> &str {
    let t = seg.trim_start();
    if let Some(rest) = t.strip_prefix('[') {
        if let Some(i) = rest.find(']') {
            return rest[i + 1..].trim_start();
        }
    }
    t
}

/// 拒绝候选的**本地护栏**（2026-11-30）：只杀"明确的假阳性"，边界情况交给模型。
///
/// 为什么需要：`REJECTION` 词表故意放宽了（「对不起」「我不想」都是泛词），
/// 而这三类句子**零成本**就能判断不是拒绝 —— 挡掉它们就不花模型的钱。
///
/// 剩下的（比如"对不起"到底是道歉还是拒绝）交给 `judge::review("rejection", …)`，
/// 因为那需要看上下文。
pub(super) fn rejection_is_valid(text: &str, matched: &str) -> bool {
    let Some(pos) = text.find(matched) else {
        return false;
    };
    let before = &text[..pos];
    // 命中词前 8 个字
    let head: String = before
        .chars()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    // ① 转述 / 引用：「他说我不喜欢你」「我说过我不喜欢你」
    if ["他说", "她说", "我说", "我说过", "你说", "听说"]
        .iter()
        .any(|w| head.contains(w))
    {
        return false;
    }
    // ② 否定 / 反话：「不是我不喜欢你」「别以为我不喜欢你」
    if ["不是", "并非", "别以", "没有"]
        .iter()
        .any(|w| head.contains(w))
    {
        return false;
    }
    // ③ 条件句：整句以 如果/要是/假如/除非 开头
    let seg = before
        .rsplit(['。', '！', '？', '\n'])
        .next()
        .unwrap_or("")
        .trim_start();
    if ["如果", "要是", "假如", "除非"]
        .iter()
        .any(|w| strip_speaker(seg).starts_with(w))
    {
        return false;
    }
    true
}

/// 规则引擎：从一段 AI 剧情回复中提取候选事件（每个信号类型最多一条）。
pub(super) fn extract_events(text: &str) -> Vec<Event> {
    let mut out = Vec::new();
    if let Some(m) = contains_any(text, CONFESSION) {
        out.push(Event {
            event_type: "confession".into(),
            matched: m,
            confidence: 0.95,
        });
    }
    if let Some(m) = contains_any(text, ACCEPTANCE) {
        out.push(Event {
            event_type: "acceptance".into(),
            matched: m,
            confidence: 0.96,
        });
    }
    if let Some(m) = contains_any(text, REJECTION).filter(|m| rejection_is_valid(text, m)) {
        out.push(Event {
            event_type: "rejection".into(),
            matched: m,
            confidence: 0.90,
        });
    }
    if let Some(m) = contains_any(text, CARE) {
        out.push(Event {
            event_type: "care".into(),
            matched: m,
            confidence: 0.85,
        });
    }
    if let Some(m) = contains_any(text, CONFLICT) {
        out.push(Event {
            event_type: "conflict".into(),
            matched: m,
            confidence: 0.85,
        });
    }
    // ===== 第三批新增信号 =====
    if let Some(m) = contains_any(text, PROMISE_WORDS).filter(|m| promise_is_valid(text, m)) {
        out.push(Event {
            event_type: "promise".into(),
            matched: m,
            confidence: 0.88,
        });
    }
    if let Some(m) = contains_any(text, SACRIFICE_WORDS) {
        out.push(Event {
            event_type: "sacrifice".into(),
            matched: m,
            confidence: 0.90,
        });
    }
    if let Some(m) = contains_any(text, BETRAYAL_WORDS) {
        out.push(Event {
            event_type: "betrayal".into(),
            matched: m,
            confidence: 0.88,
        });
    }
    out
}

/// 事件类型 → 中文名（界面显示用；避免"confession / care"这类英文直接抛给用户）
// 保留未用：事件标签词典（提案展示用，保留）
#[allow(dead_code)]
pub fn event_label(event_type: &str) -> &'static str {
    match event_type {
        "confession" => "表白",
        "acceptance" => "接受",
        "rejection" => "拒绝",
        "care" => "关心",
        "conflict" => "冲突",
        "promise" => "承诺",
        "sacrifice" => "守护",
        "betrayal" => "伤害",
        "cooldown_skip" => "冷却跳过",
        "validation_reject" => "校验拒绝",
        _ => "其它事件",
    }
}

/// 第三批：自动分析入口（供"回复后静默分析"调用）。
/// 返回 `(新增提案数, 自动应用组数)`；任何失败都只返回错误字符串，不 panic、不阻断主流程。
pub async fn auto_analyze(story_id: &str, node_id: i64) -> Result<(usize, usize), String> {
    let rep = analyze_evolution(story_id, node_id).await?;
    Ok((rep.proposals.len(), rep.applied_groups.len()))
}

/// 写入 event_logs。
pub(super) async fn log_events(
    pool: &SqlitePool,
    node_id: i64,
    events: &[Event],
) -> Result<(), sqlx::Error> {
    for e in events {
        let payload = serde_json::json!({ "matched": e.matched });
        sqlx::query(
            "INSERT INTO event_logs(node_id, event_type, payload_json, confidence, source)
             VALUES(?1, ?2, ?3, ?4, 'rule_engine')",
        )
        .bind(node_id)
        .bind(&e.event_type)
        .bind(payload.to_string())
        .bind(e.confidence)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// 记录一条非事件型日志（冷却期跳过、校验拒绝等）。
pub(super) async fn log_note(
    pool: &SqlitePool,
    node_id: i64,
    event_type: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    let payload = serde_json::json!({ "detail": detail });
    sqlx::query(
        "INSERT INTO event_logs(node_id, event_type, payload_json, confidence, source)
         VALUES(?1, ?2, ?3, 0.0, 'system')",
    )
    .bind(node_id)
    .bind(event_type)
    .bind(payload.to_string())
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod promise_rule_tests {
    use super::promise_is_valid;

    /// 承诺判定 v2：四道排除（2026-10-30，用户选 A）
    #[test]
    fn promise_excludes_negation_threat_reported_and_conditional() {
        assert!(
            promise_is_valid("我保证明天把钥匙还给你", "我保证"),
            "正常承诺要保留"
        );
        assert!(!promise_is_valid("我不保证能拦得住他", "我保证"), "否定");
        assert!(!promise_is_valid("我发誓你会后悔的", "我发誓"), "威胁");
        assert!(!promise_is_valid("他说过会答应你的", "我答应"), "转述");
        assert!(
            !promise_is_valid("如果你答应我，我就开门", "我答应"),
            "条件句"
        );
        assert!(
            !promise_is_valid("你还记得我答应你的事吗", "我答应"),
            "回忆/追问不是承诺（2026-10-31）"
        );
        assert!(
            !promise_is_valid("你还记得我答应过你什么吗", "我答应"),
            "追问带过字也不记"
        );
        assert!(
            promise_is_valid("我答应你，明天把钥匙还你", "我答应"),
            "正常承诺仍要保留"
        );
    }
}
