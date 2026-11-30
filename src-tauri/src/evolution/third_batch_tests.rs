// 从 `evolution.rs` 拆出的测试模块（第一波「只搬测试」，逻辑未改）。
//
// 模块路径仍是 `evolution::third_batch_tests` —— 因为 `evolution.rs` + `evolution/` 目录是 Rust 标准布局，
// 所以本文件里的 `use super::*` 依然指向 `evolution`，一行都不用改写。

use super::*;

#[test]
fn new_signals_are_extracted() {
    let ev = extract_events("[夏婉琴]“我保证，我一定会回来。”");
    assert!(
        ev.iter().any(|e| e.event_type == "promise"),
        "应识别承诺：{ev:?}"
    );
    let ev2 = extract_events("（他挡在她身前，替她挨了那一拳）");
    assert!(
        ev2.iter().any(|e| e.event_type == "sacrifice"),
        "应识别守护：{ev2:?}"
    );
    let ev3 = extract_events("[院长]“你太让我失望了。”他第一次说出很难听的话。");
    assert!(
        ev3.iter().any(|e| e.event_type == "betrayal"),
        "应识别伤害：{ev3:?}"
    );
    // 普通叙述不应误触发新信号
    let quiet = extract_events("（她安静地坐在窗边看书，阳光落在书页上）");
    assert!(
        !quiet
            .iter()
            .any(|e| matches!(e.event_type.as_str(), "promise" | "sacrifice" | "betrayal")),
        "普通叙述不应触发：{quiet:?}"
    );
}

/// **不许把两字词当「接受」**（2026-10-27 实测）：「可我也撑不住再吵一次」
/// 里的「我也」原来命中 ACCEPTANCE，配上上一轮的「我爱你」→ 提议关系 6 → 85。
#[test]
fn bare_woye_is_not_acceptance() {
    let ev = extract_events("*我不欠他这个。可我也撑不住再吵一次。*");
    assert!(
        !ev.iter().any(|e| e.event_type == "acceptance"),
        "「我也」不算接受：{ev:?}"
    );
    let ok = extract_events("[夏婉琴]「我也喜欢你。」");
    assert!(
        ok.iter().any(|e| e.event_type == "acceptance"),
        "「我也喜欢你」必须算接受：{ok:?}"
    );
}

/// 「推开」现在是**故意的宽词**（2026-11-30）：词表负责提候选，模型负责判。
///
/// 历史沿革：11-29 它被删过（当时没有兜底，纯关键词必把"怕传染所以推开"判成冲突）；
/// 11-30 加了模型复核之后**又加回来** —— 漏掉的代价比误判大：误判会被模型拦，
/// 漏了模型连机会都没有。这条测试锁"它确实会进候选"，防止有人以为它又被删了。
#[test]
fn push_away_is_a_candidate_for_the_judge() {
    let ev = extract_events("（她抬手抵住他的额头推开一点）");
    assert!(
        ev.iter().any(|e| e.event_type == "conflict"),
        "「推开」应进冲突候选（交给模型判）：{ev:?}"
    );
    // 宽词表也顺手把"我生气"这种漏判补上（11-30 实测：单说"我生气"原来抓不到）
    let angry = extract_events("「我生气，不是因为你提那件事。」");
    assert!(
        angry.iter().any(|e| e.event_type == "conflict"),
        "「我生气」应进候选：{angry:?}"
    );
    // 真冲突仍然要认（词表里剩下的强信号）
    let ok = extract_events("（两人吵了起来，他摔门出去）");
    assert!(
        ok.iter().any(|e| e.event_type == "conflict"),
        "真冲突必须认：{ok:?}"
    );
}
#[test]
fn event_labels_are_chinese() {
    for k in [
        "confession",
        "acceptance",
        "rejection",
        "care",
        "conflict",
        "promise",
        "sacrifice",
        "betrayal",
    ] {
        let lb = event_label(k);
        assert!(!lb.is_empty() && lb != "其它事件", "{k} 应有中文名");
    }
    assert_eq!(event_label("promise"), "承诺");
    assert_eq!(event_label("unknown_thing"), "其它事件");
}

/// **拒绝的扩词与护栏**（2026-11-30）。
///
/// 扩词的理由：原表只有 5 个精确句，现实里的拒绝几乎都漏 —— 漏掉的后果不是"少条记忆"，
/// 而是「表白被拒 → 强度 −15」不成立，**关系白不动**。
/// 护栏的理由：扩进来的「对不起 / 我不想」都是泛词，这三类必须零成本挡掉（挡掉就不花模型的钱）。
/// **注意用带 `[用户]` 前缀的写法** —— 真实链路就是这么拼的，护栏里的条件句检查依赖它被剥掉。
#[test]
fn rejection_widened_but_guarded() {
    for s in [
        "我们不合适",
        "你是个好人",
        "[AI]「对不起，我不能答应。」",
        "[AI]「我拒绝你。」",
    ] {
        let ev = extract_events(s);
        assert!(
            ev.iter().any(|e| e.event_type == "rejection"),
            "「{s}」应进拒绝候选：{ev:?}"
        );
    }
    for s in [
        "他说我不喜欢你",
        "不是我不喜欢你",
        "[用户]如果你拒绝我，我就走",
        "[用户]要是我不喜欢你，我早走了",
    ] {
        let ev = extract_events(s);
        assert!(
            !ev.iter().any(|e| e.event_type == "rejection"),
            "「{s}」不该进候选：{ev:?}"
        );
    }
}

/// **条件句护栏真的生效**（2026-11-30 修）：真实链路拼的是 `[用户] …`，
/// 以前 `starts_with("如果")` 被前缀兜住，**永远是 false** —— 这条守着它别再退化。
#[test]
fn conditional_guard_survives_speaker_prefix() {
    let ev = extract_events("[用户]如果我保证能护住你，你就留下");
    assert!(
        !ev.iter().any(|e| e.event_type == "promise"),
        "条件句里的「我保证」不该算承诺：{ev:?}"
    );
}
