// 从 `relations.rs` 拆出的测试模块（第一波「只搬测试」，逻辑未改）。
//
// 模块路径仍是 `relations::tests` —— 因为 `relations.rs` + `relations/` 目录是 Rust 标准布局，
// 所以本文件里的 `use super::*` 依然指向 `relations`，一行都不用改写。

use super::{
    assert_strength_bands, coop_legend, rel_value_line, split_for_relation, state_legend,
    STRENGTH_BANDS,
};

#[test]
fn director_tag_parse_and_strip() {
    let content =
        "〔导演指令〕强制让夏婉琴接受告白\n\n（宸熙攥紧了拳头）我不管，今天你必须给我答案。";
    assert_eq!(
        super::parse_director(content).as_deref(),
        Some("强制让夏婉琴接受告白")
    );
    assert_eq!(
        super::strip_director(content),
        "（宸熙攥紧了拳头）我不管，今天你必须给我答案。"
    );
    let only = "〔导演指令〕让雨下得更大";
    assert_eq!(super::strip_director(only), "");
    assert_eq!(super::parse_director(only).as_deref(), Some("让雨下得更大"));
    let multi = "〔导演指令〕先让院长暴怒\n再让夏婉琴摔门\n\n她说不出话。";
    assert_eq!(
        super::parse_director(multi).as_deref(),
        Some("先让院长暴怒\n再让夏婉琴摔门")
    );
    assert_eq!(super::strip_director(multi), "她说不出话。");
    assert_eq!(super::parse_director("（他笑了）你来了。"), None);
    assert_eq!(
        super::strip_director("（他笑了）你来了。"),
        "（他笑了）你来了。"
    );
    let dl = super::director_legend();
    assert!(!dl.contains('【') && !dl.contains('】'));
    // 不能自带标题：注入处已有【导演指令】前缀，重复会出现"导演指令：导演指令（…）"
    assert!(
        !dl.starts_with("导演指令"),
        "说明文案不应自带「导演指令」标题"
    );
}

#[test]
fn strength_band_boundaries() {
    // 左闭右开 + 100 单独归顶档
    assert_strength_bands();
}

#[test]
fn legend_has_no_section_marker() {
    // 图例正文不能含【】：提示词预览按【】切段，含了会被误拆成独立段
    let legend = super::strength_legend();
    assert!(!legend.contains('【'), "图例不应包含【标记");
    assert!(!legend.contains('】'), "图例不应包含】标记");
    // 2026-11-30：不再列全 5 档 —— 当前档的表演由尾部给，图例只需指向它
    assert!(
        legend.contains("数值与当下"),
        "强度图例应指向尾部的当前档：{legend}"
    );
    let sl = super::state_legend();
    assert!(
        !sl.contains('【') && !sl.contains('】'),
        "状态图例不应包含【】标记"
    );
    // v3.4 英文化试点后：脚手架是英文，**中文枚举值与含义必须原样保留**
    assert!(
        sl.contains("Relation footing")
            && sl.contains("稳定 — 冲突止于拌嘴")
            && sl.contains("破裂 — 出现回避、断绝、伤害性言行"),
        "状态图例要英文脚手架 + 中文枚举：{sl}"
    );
    let dl = super::direction_legend();
    assert!(
        !dl.contains('【') && !dl.contains('】'),
        "方向读法不应包含【】标记"
    );
    assert!(dl.contains("单向：") && dl.contains("双向：") && dl.contains("各读各的"));
}

#[test]
fn relation_state_meaning_fallback() {
    assert_eq!(super::relation_state_meaning("稳定"), "冲突止于拌嘴");
    assert_eq!(super::relation_state_meaning("紧张"), "容易升级为争执");
    assert_eq!(
        super::relation_state_meaning("破裂"),
        "出现回避、断绝、伤害性言行"
    );
    // 老数据的自由文本（动摇 / 待确认 / 空）统一按稳定
    assert_eq!(super::relation_state_meaning("动摇"), "冲突止于拌嘴");
    assert_eq!(super::relation_state_meaning(""), "冲突止于拌嘴");
}

#[test]
fn relation_rows_split_into_two_kinds() {
    // 「方向和关系」行：只有方向 + 说明，不含强度数值与状态
    let d = super::rel_direction_line("宸熙 是 夏婉琴 的「明恋」", "单向", "两人高中同学");
    assert!(d.contains("方向：单向"), "缺少方向：{d}");
    assert!(d.contains("说明：两人高中同学"), "缺少说明：{d}");
    assert!(!d.contains("强度"), "方向行不应出现强度：{d}");
    assert!(!d.contains("83"), "方向行不应出现数值：{d}");
    // 「数值与状态」行（2026-11-30 改）：只给**当前档 + 该怎么演**，不带数值
    let v = super::rel_value_line("宸熙", "夏婉琴", 83, "稳定");
    assert!(v.contains("关系「羁绊」"), "缺少当前档位：{v}");
    assert!(
        v.contains("愿意牺牲或背负") || v.contains("为对方破例"),
        "羁绊档应带上表演描述：{v}"
    );
    assert!(v.contains("态势「稳定」"), "缺少当前态势：{v}");
    assert!(
        v.contains("可以拌嘴、可以冷脸"),
        "稳定态应带上行为指引：{v}"
    );
    assert!(!v.contains("83"), "不该再输出强度数值：{v}");
    assert!(!v.contains("强度"), "不该再出现「强度」字样：{v}");
    // 状态含义只随数值行出现，方向行不得带状态
    assert!(!d.contains("状态"), "方向行不应出现状态：{d}");
}

#[test]
fn legends_do_not_repeat_titles() {
    // 各图例都不带【】标题、也不重复「关系强度档位 / 关系状态」之外的标题，
    // 保证注入后每个标题只出现一次（数据字典只放一次）
    let s = super::strength_legend();
    let st = super::state_legend();
    // 标题改为英文（英文化试点），但档位名与状态名仍是中文
    assert!(
        s.starts_with("Relationship strength"),
        "强度图例标题异常：{s}"
    );
    assert!(st.starts_with("Relation footing"), "态势图例标题异常：{st}");
    for text in [&s, &st] {
        assert!(
            !text.contains('【') && !text.contains('】'),
            "图例不得含【】：{text}"
        );
    }
    // 合成数据字典后，标题各自只出现一次
    let dict = format!("{}\n{}", s, st);
    assert_eq!(
        dict.matches("Relationship strength").count(),
        1,
        "强度标题重复"
    );
    assert_eq!(dict.matches("Relation footing").count(), 1, "态势标题重复");
}

#[test]
fn split_kinship_by_gender() {
    let s = split_for_relation("双向", "院长", "夏婉琴", "男", "女", "", "", "养父女");
    assert_eq!(s.len(), 2);
    assert!(s[0].text.contains("院长 是 夏婉琴 的 父"));
    assert!(s[1].text.contains("夏婉琴 是 院长 的 女"));
}

#[test]
fn split_same_gender_by_age() {
    let s = split_for_relation("双向", "甲", "乙", "女", "女", "45", "20", "母女");
    assert_eq!(s.len(), 2);
    assert!(s[0].text.contains("甲 是 乙 的 母"));
    assert!(s[1].text.contains("乙 是 甲 的 女"));
}

#[test]
fn split_fallback_from_when_unknown() {
    let s = split_for_relation("双向", "甲", "乙", "", "", "", "", "姐弟");
    assert_eq!(s.len(), 2);
    assert!(s[0].text.contains("甲 是 乙 的 姐"));
}

#[test]
fn split_generic_bilateral_and_stranger() {
    let g = split_for_relation("双向", "甲", "乙", "", "", "", "", "同学");
    assert_eq!(g.len(), 2);
    assert!(g[0].text.contains("甲 是 乙 的「同学」"));
    let s = split_for_relation("双向", "甲", "乙", "", "", "", "", "陌生人");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].text, "甲 和 乙 是陌生人");
}

#[test]
fn single_direction_is_not_split() {
    assert!(split_for_relation("单向", "甲", "乙", "男", "女", "", "", "父女").is_empty());
}

// ===== v3.4：配合度段与强度档位必须同源 =====

/// **反漂移锁**：配合度段的每个档位名/边界都必须来自 STRENGTH_BANDS。
///
/// 为什么需要：配合度段曾经在提示词里**手写**了一份档位（写成「客气/熟识」、
/// 边界 0-19/20-39），而真相是「相识/亲近/交心」、0-20/20-40。
/// 两套映射并存时模型会自己做隐式映射，映射错了就出现"疏离档却放行"（用户实测）。
/// 现在由常量生成，这条测试守住"再有人手写一份"。
#[test]
fn check_uses_full_legend_generation_uses_short_one() {
    // 2026-11-30 拆分：检查功能拿「描述 vs 标尺」对照，必须看到全 5 档；
    // 生成链路只演当前档，看到全表反而要自己比对。
    let full = super::strength_legend_full();
    assert!(
        full.contains("0-20 疏离") && full.contains("Meaning:"),
        "检查用的图例必须是全 5 档：{full}"
    );
    let short = super::strength_legend();
    assert!(
        !short.contains("0-20 疏离"),
        "生成用的图例不该再列 5 档（当前档在尾部给）：{short}"
    );
}

#[test]
fn coop_legend_is_generated_from_bands() {
    let s = coop_legend();
    // 2026-11-30：5 档不再进静态段（当前档的态度在尾部给），
    // 但每个档位的配合说明**必须还在常量里**，且能按档位名取到 —— 这条守住"再有人手写一份"。
    for (name, _lo, _hi, _d, _a, coop) in STRENGTH_BANDS.iter() {
        assert_eq!(
            super::strength_coop(name),
            *coop,
            "strength_coop 取不到 {name} 的配合说明（常量被改了？）"
        );
    }
    // 静态段只留硬规则：不许再列「区间 + 档位名」那种全表形式（那会跟尾部的当前档重复）。
    // 注意：硬规则里**可以**引用单个档位名（例如「关系在『疏离』档且对方提出亲密接触」），那是必要的。
    for (name, lo, hi, _d, _a, _c) in STRENGTH_BANDS.iter() {
        assert!(
            !s.contains(&format!("{lo}-{hi} {name}")),
            "配合度段不该再列档位区间「{lo}-{hi} {name}」，当前档在尾部给：{s}"
        );
    }
    for wrong in ["客气", "熟识"] {
        assert!(
            !s.contains(wrong),
            "配合度段出现了非官方档位名「{wrong}」：{s}"
        );
    }
    for must in [
        "默认拒绝",
        "必须**明确拒绝**",
        "拒绝之后就停住",
        "低理智 ≠ 好说话",
        "输出前自检",
    ] {
        assert!(s.contains(must), "配合度段缺少约束「{must}」：{s}");
    }
}

// ===== v3.7.0：导演指令「必须达成 + 必须付代价」 =====

/// 口径回归锁：这几件事必须同时在，少一条就会退回旧毛病。
///   ｜必须达成｜→ 不许整轮不推进（模型最爱写"她摇头，什么都没发生"）；
///   ｜必须付代价｜→ 疏离档不许白给；
///   ｜不得白给｜ → 封死"嘴上拒绝、身体先软"和心理独白抹抗拒这两条捷径。
/// 另：**不许出现「可以拒绝」** —— 能不能拒是软件层判的（强度 = 0 前端直接锁，
/// 见 `src/lib/directorGate.ts`）。写进提示词模型就会把它当默认行为——
/// 配合度段当年把「倾向」当绿灯，是同一个坑。
#[test]
fn director_legend_demands_a_visible_price() {
    let dl = super::director_legend();
    for must in [
        "必须达成",
        "必须付代价",
        "不得白给",
        "写出转变过程",
        "强度 0",
    ] {
        assert!(dl.contains(must), "导演指令说明缺少「{must}」：{dl}");
    }
    for banned in ["可以拒绝", "必须执行"] {
        assert!(
            !dl.contains(banned),
            "导演指令说明不应再出现「{banned}」：{dl}"
        );
    }
}

/// 关系"态势"与角色"当下"必须用不同的词，避免同一个「状态」三义互相污染
#[test]
fn state_and_present_moment_use_distinct_words() {
    let footing = state_legend();
    assert!(
        footing.contains("Relation footing"),
        "关系段的英文标题应改掉 state：{footing}"
    );
    let line = rel_value_line("A", "B", 83, "稳定");
    assert!(
        line.contains("态势"),
        "关系值行应用「态势」而不是「状态」：{line}"
    );
    assert!(!line.contains("状态"), "关系值行不该再出现「状态」：{line}");

    let stat = crate::characters::stat_value_line("夏婉琴", 30, 55, 25, "刚被拒绝");
    assert!(stat.contains("当下"), "角色属性行应用「当下」：{stat}");
    assert!(
        !stat.contains("状态"),
        "角色属性行不该再出现「状态」：{stat}"
    );
}
