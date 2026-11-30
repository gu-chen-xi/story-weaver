use serde_json::json;
use sqlx::SqlitePool;
use std::time::Duration;

use crate::db;
use crate::keychain;

/// 云端请求的统一客户端（**唯一构造处**）。
///
/// 2026-11-30：原来 11 处各写 `crate::api::http_client()` —— 那是**无超时**客户端。
/// 其中 **6 处连请求级 `.timeout()` 都没有**（`test_connection` / 求原谅 / 演进判定 /
/// AI 校对 / 日摘要 / smoke 测试）：上游半开时它们会**永久挂住**，界面只会一直转圈。
///
/// 而 `generate_stream.rs` 的两处测试注释早就写着「守卫禁止 `Client::new()`（防无超时客户端回潮）」
/// —— **那条守卫从来没存在过**。现在补上（见 `http_guard.rs`）。
///
/// 这里是**兜底超时**：调用方要更长/更短，继续在 `RequestBuilder` 上叠 `.timeout()`
/// —— reqwest 的语义是**请求级覆盖客户端级**，所以出图那几处 180s 的精度不受影响。
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("构造 HTTP 客户端失败")
}

/// 云端 chat completions 的完整地址（**唯一拼法**）。
///
/// 2026-11-30：原来 `api` / `generate_stream` / `check` / `pardon` / `timeline` /
/// `evolution::judge` 六个模块各拼各的 `format!("{}/chat/completions", base.trim_end_matches('/'))`。
/// 收敛到这里的原因不是"整洁"，而是**将来接第二个协议时只改一处**：
/// 协议分叉（chat/completions ↔ responses）的入口应该是这里 + `StreamProtocol`，
/// 而不是散在五个模块里。
///
/// 尾斜杠一律吃掉：用户填 `https://api.deepseek.com/v1/` 和 `…/v1` 必须等价。
pub fn chat_completions_url(base_url: &str) -> String {
    format!("{}/chat/completions", base_url.trim_end_matches('/'))
}

#[derive(serde::Serialize)]
pub struct TestResult {
    pub ok: bool,
    pub detail: String,
    pub reply: Option<String>,
}

pub async fn test_connection(pool: &SqlitePool) -> Result<TestResult, String> {
    // 读配置
    let base_url = db::get_config(pool, "model.base_url")
        .await
        .map_err(|e| format!("读 base_url 失败: {e}"))?
        .unwrap_or_else(|| "https://api.deepseek.com/v1".to_string());
    let model = db::get_config(pool, "model.name")
        .await
        .map_err(|e| format!("读 model.name 失败: {e}"))?
        .unwrap_or_else(|| "deepseek-chat".to_string());

    // 读 Key
    let api_key = keychain::get_api_key("openai_api_key".to_string())
        .map_err(|e| format!("读 API Key 失败: {e}"))?;
    let api_key = match api_key {
        Some(k) if !k.is_empty() => k,
        _ => {
            return Ok(TestResult {
                ok: false,
                detail: "尚未设置 API Key（请到设置里填）".to_string(),
                reply: None,
            });
        }
    };

    let url = chat_completions_url(&base_url);
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": "请只回复两个字：你好"}],
        "max_tokens": 20,
        "stream": false
    });

    let client = crate::api::http_client();
    let resp = client
        .post(&url)
        .bearer_auth(&api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {e}"))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读响应失败: {e}"))?;

    if !status.is_success() {
        return Ok(TestResult {
            ok: false,
            detail: format!(
                "HTTP {}: {}",
                status.as_u16(),
                &text.chars().take(300).collect::<String>()
            ),
            reply: None,
        });
    }

    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| {
        format!(
            "解析 JSON 失败: {e}; body={}",
            text.chars().take(300).collect::<String>()
        )
    })?;
    let reply = v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();

    Ok(TestResult {
        ok: true,
        detail: format!("HTTP 200，model={model}"),
        reply: Some(reply),
    })
}

#[cfg(test)]
mod tests {
    use super::chat_completions_url;

    /// 尾斜杠必须吃掉：用户填 `…/v1` 与 `…/v1/` 必须等价。
    /// 多级路径也不许被截断（代理/兼容端点常见 `/openai/compat/v1` 这种）。
    #[test]
    fn url_swallows_trailing_slash() {
        assert_eq!(
            chat_completions_url("https://api.deepseek.com/v1"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("http://127.0.0.1:11434/"),
            "http://127.0.0.1:11434/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://x.com/openai/compat/v1/"),
            "https://x.com/openai/compat/v1/chat/completions"
        );
    }
}
