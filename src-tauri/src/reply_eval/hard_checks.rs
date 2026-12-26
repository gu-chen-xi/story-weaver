//! 主回复评测里的确定性硬检查。
//!
//! 这里只放**不调模型**就能判定的红线。OOC、出戏、抢玩家主动权等需要理解
//! 语境，全部交给评委，不在这里用关键词冒充判断。

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct HardFailure {
    pub kind: String,
    pub detail: String,
    pub line: Option<usize>,
    pub excerpt: Option<String>,
}

fn excerpt(line: &str, max_chars: usize) -> String {
    let mut s: String = line.trim().chars().take(max_chars).collect();
    if line.trim().chars().count() > max_chars {
        s.push('…');
    }
    s
}

fn matching_close(open: char) -> Option<char> {
    match open {
        '【' => Some('】'),
        '[' => Some(']'),
        '［' => Some('］'),
        _ => None,
    }
}

fn trim_dialogue_prefix(mut s: &str) -> &str {
    loop {
        let next = s.trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '：' | '-' | '—' | '–' | '*' | '_' | '｜' | '|')
        });
        if next.len() == s.len() {
            return next;
        }
        s = next;
    }
}

fn looks_like_dialogue_quote(s: &str) -> bool {
    matches!(
        s.trim_start().chars().next(),
        Some('“' | '”' | '"' | '「' | '『')
    )
}

/// 找出台词前误写成 `【AI】` / `【用户】` 的地方。
///
/// 塘主定的绝对扣分项是**台词前面的标签**，不是正文里恰好出现「AI」两个字。
/// 所以这里只在括号标签后（允许冒号、空白、Markdown 粗体）紧跟引号时命中。
/// 兼容全角 `【】`、ASCII `[]`、全角方括号 `［］`；「ai」大小写不敏感。
pub(crate) fn check_hard_failures(reply: &str) -> Vec<HardFailure> {
    let mut out = Vec::new();
    for (idx, line) in reply.lines().enumerate() {
        let mut cursor = 0usize;
        while cursor < line.len() {
            let Some((rel_open, open)) = line[cursor..]
                .char_indices()
                .find(|(_, c)| matching_close(*c).is_some())
            else {
                break;
            };
            let open_idx = cursor + rel_open;
            let Some(close) = matching_close(open) else {
                cursor = open_idx + open.len_utf8();
                continue;
            };
            let inner_start = open_idx + open.len_utf8();
            let Some(rel_close) = line[inner_start..].find(close) else {
                cursor = open_idx + open.len_utf8();
                continue;
            };
            let close_idx = inner_start + rel_close;
            let label = line[inner_start..close_idx].trim().to_ascii_lowercase();
            let tail_start = close_idx + close.len_utf8();
            let tail = trim_dialogue_prefix(&line[tail_start..]);
            if (label == "ai" || label == "用户") && looks_like_dialogue_quote(tail) {
                let original_label = &line[inner_start..close_idx];
                out.push(HardFailure {
                    kind: "forbidden_speaker_label".to_string(),
                    detail: format!(
                        "第 {} 行台词前的说话人标签是「{}」，不是角色名（禁止 【AI】/【用户】）。",
                        idx + 1,
                        open.to_string() + original_label.trim() + &close.to_string()
                    ),
                    line: Some(idx + 1),
                    excerpt: Some(excerpt(line, 160)),
                });
            }
            // 继续往后找；不在闭合处整体跳过，避免漏掉嵌套或同一行后面的标签。
            cursor = open_idx + open.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_forbidden_labels_before_dialogue() {
        for s in [
            "【AI】“你来了。”",
            "【ai】：“你来了。”",
            "【用户】“我来了。”",
            "  [用户] \"我来了。\"",
            "［Ai］： “你来了。”",
            "**【AI】**：“你来了。”",
            "（她抬起眼）\n【用户】“我来了。”",
        ] {
            let hits = check_hard_failures(s);
            assert!(!hits.is_empty(), "应当命中：{s}");
            assert_eq!(hits[0].kind, "forbidden_speaker_label");
        }
    }

    #[test]
    fn normal_speaker_labels_and_narrative_mentions_do_not_hit() {
        for s in [
            "[林晚]“你来了。”",
            "【林晚】“你来了。”",
            "（她看见白板上的【AI】两个字，没有作声。）",
            "“【ai】只是个词，不能贴在我脸上。”",
            "【AI】不是台词标签，只是提到这个词。",
            "【用户】这两个大字写在门牌上。",
        ] {
            let hits = check_hard_failures(s);
            assert!(hits.is_empty(), "不应命中：{s}\n{hits:?}");
        }
    }

    #[test]
    fn reports_line_number() {
        let hits = check_hard_failures("第一行\n【ai】“第二行的问题。”");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, Some(2));
    }
}
