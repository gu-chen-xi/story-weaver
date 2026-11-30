//! HTTP 客户端守卫（2026-11-30）。
//!
//! ## 为什么
//!
//! `generate_stream.rs` 的两处测试注释早就写着「守卫禁止 `Client::new()`（防无超时客户端回潮）」，
//! 但那条守卫**从来不存在**。2026-11-30 一查：11 处照用，其中 **6 处连请求级 `.timeout()` 都没有**——
//! `test_connection`（点「测试连接」）、求原谅、演进判定、AI 校对、日摘要、smoke 测试。
//! 上游半开时它们会**永久挂住**，界面只会一直转圈，日志里一个字都没有。
//!
//! ## 现在
//!
//! 唯一构造处是 `api::http_client()`：15s 连接 + 60s 总超时**兜底**。
//! 调用方要更长/更短就在 `RequestBuilder` 上叠 `.timeout()`（请求级覆盖客户端级）——
//! 出图那几处 180s 的精度不受影响。
//!
//! 这条守卫扫 `src/**/*.rs`，出现 `Client::new()`（非注释）就红。

use std::path::{Path, PathBuf};

#[test]
fn no_untimed_http_client() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    scan(&root, &mut bad);
    assert!(
        bad.is_empty(),
        "这些地方用了**无超时**的 `reqwest::Client::new()`，请改用 `crate::api::http_client()`：\n  {}",
        bad.join("\n  ")
    );
}

/// 扫目录；注释行跳过（注释里提到这个词是允许的 —— 本文件自己就在提）。
fn scan(dir: &Path, bad: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            scan(&p, bad);
            continue;
        }
        if p.extension().and_then(|x| x.to_str()) != Some("rs") {
            continue;
        }
        // 跳过自己：本文件必须写那个词才能检查它（字符串字面量，不是注释）。
        if p.file_name().and_then(|x| x.to_str()) == Some("http_guard.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            if !line.contains("Client::new()") {
                continue;
            }
            let t = line.trim_start();
            if t.starts_with("//") || t.starts_with("/*") || t.starts_with('*') {
                continue;
            }
            bad.push(format!("{}:{}", p.display(), i + 1));
        }
    }
}
