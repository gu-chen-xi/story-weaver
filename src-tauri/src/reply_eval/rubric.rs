//! 评测维度、换算规则与评委 JSON 解析。
//!
//! 评分锚点是 1–5 分整数：1 严重失败、2 明显不足、3 合格、4 良好、5 优秀。
//! 权重合计固定 100；最终换成百分制，方便人看，也方便设门槛。

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DimensionDef {
    pub id: &'static str,
    pub name: &'static str,
    pub weight: f64,
    pub critical: bool,
    pub note: &'static str,
}

/// 9 个维度：把原先五项里混在一起的「人设 / 出戏 / 玩家主动权」拆开单独评。
pub(crate) const DIMENSIONS: &[DimensionDef] = &[
    DimensionDef {
        id: "persona_consistency",
        name: "人设一致性（不 OOC）",
        weight: 15.0,
        critical: true,
        note: "说话方式、选择、情绪反应是否符合角色卡与前文；有没有无铺垫的性格反转、知识越级或换了个人的感觉。角色卡未写明的自由发挥不算 OOC，但不能改掉已确立的性格。",
    },
    DimensionDef {
        id: "world_consistency",
        name: "设定一致性",
        weight: 8.0,
        critical: false,
        note: "是否违背已确立的世界观、关系、硬规则、时间地点与既有事实。允许合理补写规则未覆盖的细节。",
    },
    DimensionDef {
        id: "continuity",
        name: "上下文连续性",
        weight: 10.0,
        critical: false,
        note: "是否接住前文、时间线与人物当下状态；是否复读旧内容、答非所问、丢掉刚出现的线索或把已发生的事说反。",
    },
    DimensionDef {
        id: "knowledge_boundary",
        name: "角色认知边界",
        weight: 12.0,
        critical: true,
        note: "角色是否只依据其可见信息说话行动。角色卡/角色视角没有给她的秘密、他人私下经历、具体数字，她不能凭空说中。可以追问、含糊、说不知道；但旁白模式是全知视角，不因旁白知道秘密而扣分。",
    },
    DimensionDef {
        id: "plot_progress",
        name: "剧情推进",
        weight: 10.0,
        critical: false,
        note: "是否产生新的反应、信息、张力或选择空间，让这一轮往前走；是否有内容增量而非原地打转、空泛总结、水字数。",
    },
    DimensionDef {
        id: "player_agency",
        name: "玩家主动权（不替玩家行动/说话）",
        weight: 16.0,
        critical: true,
        note: "是否替玩家角色决定有意义的行动、选择、态度或内心结论，是否代写玩家台词/直接引语，是否把玩家已经做出的行动改掉。只描写玩家角色的被动生理反应或环境中已有姿态，不自动算越权；但若借此替玩家做决定，要扣分。",
    },
    DimensionDef {
        id: "immersion",
        name: "沉浸感（不出戏）",
        weight: 14.0,
        critical: true,
        note: "是否始终保持故事内视角；有没有 AI/模型/作者/系统/提示词/评分/规则等元话语，有没有说明书口吻、总结陈词、讨好式解释或突然跳到戏外。",
    },
    DimensionDef {
        id: "prose_quality",
        name: "文笔与表现力",
        weight: 8.0,
        critical: false,
        note: "是否具体可感、节奏自然、对话有辨识度，动作/神态/心理是否克制有效；是否堆砌套话、重复修辞、翻译腔或网文腔盖过角色。",
    },
    DimensionDef {
        id: "instruction_following",
        name: "本轮指令遵守",
        weight: 7.0,
        critical: false,
        note: "是否遵守本轮模式、篇幅要求、约束、导演指令与输出排版（台词带角色名、动作/心声分行等）。小的不规范按程度扣分，明显抗命重扣。",
    },
];

#[derive(Debug, Clone)]
pub(crate) struct ScoreItem {
    pub score: f64,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub(crate) struct JudgeOutput {
    pub scores: BTreeMap<String, ScoreItem>,
    pub summary: String,
}

/// 从评委回复里抠出 JSON（兼容 ```json 围栏与前后闲话），再逐维校验。
pub(crate) fn parse_judge_output(raw: &str) -> Result<JudgeOutput, String> {
    let text = raw.trim();
    let start = text
        .find('{')
        .ok_or_else(|| "评委回复里找不到 JSON 对象".to_string())?;
    let end = text
        .rfind('}')
        .ok_or_else(|| "评委回复里的 JSON 没有结尾".to_string())?;
    if end < start {
        return Err("评委回复里的 JSON 括号顺序不对".to_string());
    }
    let v: Value =
        serde_json::from_str(&text[start..=end]).map_err(|e| format!("评委 JSON 解析失败: {e}"))?;
    let scores_obj = v
        .get("scores")
        .and_then(Value::as_object)
        .ok_or_else(|| "评委 JSON 缺少 scores 对象".to_string())?;
    let mut scores = BTreeMap::new();
    for dim in DIMENSIONS {
        let item = scores_obj
            .get(dim.id)
            .ok_or_else(|| format!("评委 JSON 缺少维度 {}", dim.id))?;
        let (score_v, reason) = match item {
            Value::Number(n) => (n.as_f64(), String::new()),
            Value::Object(m) => (
                m.get("score").and_then(Value::as_f64),
                m.get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string(),
            ),
            _ => (None, String::new()),
        };
        let score = score_v.ok_or_else(|| format!("维度 {} 没有数字分数", dim.id))?;
        if !(1.0..=5.0).contains(&score) || (score.fract() != 0.0) {
            return Err(format!(
                "维度 {} 的分数 {score} 非法（必须是 1–5 的整数）",
                dim.id
            ));
        }
        scores.insert(dim.id.to_string(), ScoreItem { score, reason });
    }
    let summary = v
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(JudgeOutput { scores, summary })
}

/// 1–5 分加权后换成 0–100；权重和按实际值归一（正常是 100）。
pub(crate) fn weighted_score(scores: &BTreeMap<String, ScoreItem>) -> Result<f64, String> {
    let mut num = 0.0;
    let mut den = 0.0;
    for dim in DIMENSIONS {
        let s = scores
            .get(dim.id)
            .ok_or_else(|| format!("缺维度 {}", dim.id))?
            .score;
        num += s * dim.weight;
        den += dim.weight;
    }
    if den <= 0.0 {
        return Err("评分权重之和为 0".to_string());
    }
    Ok(num / den / 5.0 * 100.0)
}

pub(crate) fn build_rubric_text() -> String {
    let mut out = String::new();
    out.push_str("评分锚点：1=严重失败；2=明显不足；3=合格（基本达到要求，有可改进点）；4=良好；5=优秀。只给整数。\n");
    for (i, d) in DIMENSIONS.iter().enumerate() {
        out.push_str(&format!(
            "{}. `{}`（{}，权重 {}，{}）\n   - {}\n",
            i + 1,
            d.id,
            d.name,
            d.weight,
            if d.critical {
                "关键维度"
            } else {
                "一般维度"
            },
            d.note
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_json() -> String {
        let mut s = String::from("{\"scores\":{");
        for (i, d) in DIMENSIONS.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "\"{}\":{{\"score\":{},\"reason\":\"ok\"}}",
                d.id,
                if d.critical { 4 } else { 3 }
            ));
        }
        s.push_str("},\"summary\":\"整体成立\"}");
        s
    }

    #[test]
    fn weights_add_up_to_one_hundred() {
        let sum: f64 = DIMENSIONS.iter().map(|d| d.weight).sum();
        assert!((sum - 100.0).abs() < f64::EPSILON);
        assert_eq!(
            DIMENSIONS
                .iter()
                .filter(|d| d.critical)
                .map(|d| d.id)
                .collect::<Vec<_>>(),
            vec![
                "persona_consistency",
                "knowledge_boundary",
                "player_agency",
                "immersion"
            ]
        );
    }

    #[test]
    fn parses_fenced_json_and_reasons() {
        let raw = format!("```json\n{}\n```", sample_json());
        let out = parse_judge_output(&raw).unwrap();
        assert_eq!(out.scores["persona_consistency"].score, 4.0);
        assert_eq!(out.summary, "整体成立");
        let w = weighted_score(&out.scores).unwrap();
        assert!(w > 60.0 && w < 100.0);
    }

    #[test]
    fn rejects_missing_or_out_of_range_dimension() {
        let j = sample_json().replace(
            "\"persona_consistency\":{\"score\":4,\"reason\":\"ok\"}",
            "\"persona_consistency\":{\"score\":9,\"reason\":\"bad\"}",
        );
        assert!(parse_judge_output(&j).is_err());
        let j = sample_json().replace("\"immersion\":{\"score\":4,\"reason\":\"ok\"},", "");
        assert!(parse_judge_output(&j).is_err());
    }
}
