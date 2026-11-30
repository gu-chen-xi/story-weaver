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

/// 是否向云端请求发 `thinking: {"type":"disabled"}`（**默认 true**）。
///
/// 为什么需要这个开关：`thinking` 是 **DeepSeek 系的扩展字段，OpenAI 官方会对未知参数返 400**。
/// 默认发——本项目默认模型就是 DeepSeek 系，而思考型模型不关思考时会：
///   · 主对话：token 全进 reasoning、`content` 恒空 → 界面「AI 返回空内容」；
///   · 测试连接：20 token 被思考吃光 → key 明明是好的却报失败。
/// 连官方 API 的用户在 `configs` 表把 `model.disable_thinking` 设成 `"false"` 即可（暂未做 UI 开关）。
pub async fn disable_thinking(lib: &SqlitePool) -> bool {
    match db::get_config(lib, "model.disable_thinking").await {
        Ok(Some(v)) => v.trim() != "false",
        _ => true,
    }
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
    let mut body = json!({
        "model": model,
        "messages": [{"role": "user", "content": "请只回复两个字：你好"}],
        "max_tokens": 20,
        "stream": false
    });
    // 2026-11-30：**测试连接必须关思考**。
    // 思考型模型会把 20 个 token 全写进 reasoning、`content` 恒为空 ——
    // 于是 key 明明是好的，"测试连接"却报失败（本地_rules / 摘要踩过同一个坑）。
    if disable_thinking(pool).await {
        body["thinking"] = json!({"type": "disabled"});
    }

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
    use super::{chat_completions_url, disable_thinking};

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
    /// 2026-11-30：默认**要**发 `thinking: disabled`（思考模型不关会"空内容"）；
    /// 设成 `"false"` 才关 —— 给连 OpenAI 官方的用户留的出口（那边对未知参数返 400）。
    #[tokio::test]
    async fn disable_thinking_defaults_true_and_can_be_turned_off() {
        use sqlx::sqlite::SqlitePool;
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE configs (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        assert!(disable_thinking(&pool).await, "没设过 = 默认 true");
        crate::db::set_config(&pool, "model.disable_thinking", "false")
            .await
            .unwrap();
        assert!(!disable_thinking(&pool).await, "设成 false 应关掉");
        crate::db::set_config(&pool, "model.disable_thinking", "true")
            .await
            .unwrap();
        assert!(disable_thinking(&pool).await, "设回 true 应恢复");
    }
}
