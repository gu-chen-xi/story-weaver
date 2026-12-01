//! 手机端远程访问（`feat/ios-remote`，2026-12-01 起）。
//!
//! ## 形态
//!
//! 跟 DSH 那套一致：**桌面是 Host，手机是浏览器**。不是"给 iPhone 编译一个 app"——
//! 那需要 macOS + Xcode + 开发者账号，而且数据在桌面 SQLite 里，装了 app 照样得连回来。
//!
//! ## 第一版边界（故意的）
//!
//! * **只读**：故事列表 / 节点 / 消息。写操作、Key、删库一律不提供路由 —— 没有路由就调不到，
//!   比"路由里判断一下"更难出漏。
//! * **只绑 127.0.0.1**：先保证"本地能通"，局域网暴露必须等配对码做完（见 TODO）。
//! * Key 永远不出桌面：手机只拿渲染结果，拿不到任何凭据。
//!
//! ## TODO（下一刀）
//!
//! * 绑 `0.0.0.0` + 一次性配对码换 token（参考 `dsh-api-remote-access` 的"方法级、非主人 Peer"）
//! * 手机页加输入框 → 走 `generate_stream` 的流式通道
//! * 按 Peer 返回不同入口（`per-Peer index transform`），手机页不必和桌面共用前端

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use std::net::SocketAddr;

/// 手机页（内联 HTML，零构建 —— 不跟桌面那 36 个页面共用前端）
const PAGE: &str = include_str!("mobile_page.html");

/// 监听端口。挑一个不常用的，避免和 Ollama(11434) / 立绘服务(7860) 撞。
const PORT: u16 = 17321;

/// 路由表（抽出来是为了测试：测试用随机端口起一份，不碰真实端口）。
pub(crate) fn router() -> Router {
    Router::new()
        .route("/m", get(page))
        .route("/m/", get(page))
        .route("/m/api/health", get(health))
        .route("/m/api/stories", get(stories))
}

/// 启动 HTTP 服务（后台 task，失败只打日志、不影响桌面正常用）。
pub async fn start() {
    let app = router();

    let addr = SocketAddr::from(([127, 0, 0, 1], PORT));
    match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => {
            eprintln!("[mobile] 手机端服务已启动：http://{addr}/m");
            if let Err(e) = axum::serve(listener, app).await {
                eprintln!("[mobile] 服务异常退出：{e}");
            }
        }
        Err(e) => {
            // 端口被占 / 权限不足都不该影响桌面主流程
            eprintln!("[mobile] 启动失败（{addr}）：{e}");
        }
    }
}

async fn page() -> impl IntoResponse {
    (
        StatusCode::OK,
        [
            ("content-type", "text/html; charset=utf-8"),
            // 手机页是独立文档，不继承桌面 WebView 的 CSP；这里自己收紧
            (
                "content-security-policy",
                "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: portrait: http://portrait.localhost; connect-src 'self'",
            ),
        ],
        PAGE,
    )
}

async fn health() -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "app": "story-weaver",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": "read-only"
    }))
}

/// 故事列表（只读）。
async fn stories() -> impl IntoResponse {
    let pool = match crate::db::library_pool().await {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": format!("打开库失败：{e}") })),
            )
                .into_response()
        }
    };
    match crate::db::list_stories(&pool).await {
        Ok(list) => Json(json!({ "ok": true, "stories": list })).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取故事失败：{e}") })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 起一份随机端口的服务（不碰 17321，避免和真跑的桌面打架）。
    async fn spawn_test_server() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn health_reports_read_only_and_version() {
        let base = spawn_test_server().await;
        let r = reqwest::get(format!("{base}/m/api/health")).await.unwrap();
        assert_eq!(r.status(), 200);
        let j: serde_json::Value = r.json().await.unwrap();
        assert_eq!(j["ok"], true, "health 应返回 ok=true：{j}");
        assert_eq!(j["app"], "story-weaver");
        assert_eq!(j["mode"], "read-only");
    }

    #[tokio::test]
    async fn page_is_served_with_own_csp() {
        let base = spawn_test_server().await;
        let r = reqwest::get(format!("{base}/m")).await.unwrap();
        assert_eq!(r.status(), 200);
        // 手机页是独立文档：必须自带 CSP，不能裸奔
        let csp = r
            .headers()
            .get("content-security-policy")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        assert!(csp.contains("default-src 'self'"), "手机页缺少 CSP：{csp}");
        let body = r.text().await.unwrap();
        assert!(body.contains("手机端"), "页面内容异常");
    }

    /// 只读边界：写操作/删库/Key 这些**根本没有路由**，连 404 之外的入口都不该有。
    #[tokio::test]
    async fn no_write_route_exists() {
        let base = spawn_test_server().await;
        for path in ["/m/api/delete_story", "/m/api/api_key", "/m/api/generate"] {
            let r = reqwest::get(format!("{base}{path}")).await.unwrap();
            assert_eq!(
                r.status(),
                404,
                "{path} 不该存在（只读版不提供写/Key 路由）"
            );
        }
    }
}
