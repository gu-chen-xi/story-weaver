//! 手机端远程访问（`feat/ios-remote`，2026-12-01 起）。
//!
//! ## 形态
//!
//! 跟 DSH 那套一致：**桌面是 Host，手机是浏览器**。不是"给 iPhone 编译一个 app"——
//! 那需要 macOS + Xcode + 开发者账号，而且数据在桌面 SQLite 里，装了 app 照样得连回来。
//!
//! ## 配对（2026-12-01 第二刀）
//!
//! 用户定的规则：电脑生成一个动态码，手机输对了才连；**连上就锁定**，之后新的配对一律拒绝，
//! 直到电脑手动「重新生成」。
//!
//! 实现上把"锁定连接"落成**锁定 token** —— HTTP 是无状态的，没有"连接"可锁；
//! 发一个 token 给手机存着，服务端只认它，效果相同且刷新/锁屏后还能用。
//!
//! 三道防暴力（缺一不可）：
//! * 码 **5 分钟**过期；
//! * 错 **3 次**作废并要重新生成；
//! * 已配对后 `/api/pair` 直接 403（不给猜的机会）。
//!
//! ## 只读边界
//!
//! 写操作 / Key / 删库**根本没有路由** —— 没有路由就调不到，比"路由里判断一下"更难出漏。

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 手机页（内联 HTML，零构建 —— 不跟桌面那 36 个页面共用前端）
const PAGE: &str = include_str!("mobile_page.html");

/// 监听端口。挑一个不常用的，避免和 Ollama(11434) / 立绘服务(7860) 撞。
const PORT: u16 = 17321;

/// 码的有效期
const CODE_TTL: Duration = Duration::from_secs(300);
/// 最多错几次就作废
const MAX_FAILS: u32 = 3;

/// 配对结果的持久化键（2026-12-02）。
///
/// 为什么要持久化：配对状态原来是**进程内内存**，软件一重启 token 就没了 ——
/// 手机端会突然 401、退回配对页，用户看到的是"昨天还好好的，今天连不上了"（塘主实测）。
/// 存进 `library.db` 的 `configs` 后，重启能恢复；要断开仍然靠「重新生成」/「踢掉」。
const CFG_TOKEN: &str = "mobile.pair_token";
const CFG_REMOTE: &str = "mobile.pair_remote";

/// 配对状态（进程内，重启即清空 —— 重启后本来就要重新配）
#[derive(Debug)]
struct Pairing {
    /// 当前有效码（6 位数字）
    code: String,
    /// 码的生成时刻
    created: Instant,
    /// 本次码已经错了几次
    fails: u32,
    /// 已配对设备的 token（None = 还没人配上）
    token: Option<String>,
    /// 已连接设备的描述（IP · 时间），只给人看
    remote: Option<String>,
}

impl Pairing {
    fn new() -> Self {
        Self {
            code: gen_code(),
            created: Instant::now(),
            fails: 0,
            token: None,
            remote: None,
        }
    }

    /// 码还有效吗（没过期、没错光）
    fn code_alive(&self) -> bool {
        self.fails < MAX_FAILS && self.created.elapsed() < CODE_TTL
    }

    /// 码还剩多少秒（过期或作废给 0）
    fn code_remaining(&self) -> u64 {
        if !self.code_alive() {
            return 0;
        }
        CODE_TTL.saturating_sub(self.created.elapsed()).as_secs()
    }

    /// 重新生成码：**同时作废旧 token**（用户点"重新生成"就是要换设备）
    fn regen(&mut self) {
        self.code = gen_code();
        self.created = Instant::now();
        self.fails = 0;
        self.token = None;
        self.remote = None;
    }
}

/// 6 位数字码。用 uuid v4 的字节取模 —— 项目已依赖 uuid，不必再引 rand。
fn gen_code() -> String {
    let u = uuid::Uuid::new_v4();
    let b = u.as_bytes();
    let n = (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000) as u32;
    format!("{n:06}")
}

/// 当前配对状态快照（给桌面端读：显示码、剩余时间、已连设备）
pub fn status() -> Value {
    let pairing = shared();
    let guard = pairing.lock().unwrap();
    json!({
        "code": guard.code,
        "remaining_secs": guard.code_remaining(),
        "code_alive": guard.code_alive(),
        "paired": guard.token.is_some(),
        "remote": guard.remote,
        "port": PORT,
        "lan_ip": lan_ip(),
        "url": format!("http://{}:{PORT}/m", lan_ip()),
    })
}

/// 电脑端「重新生成」：换码并踢掉已连设备。
pub async fn regenerate() -> Value {
    let (code, remaining) = {
        let pairing = shared();
        let mut guard = pairing.lock().unwrap();
        guard.regen();
        (guard.code.clone(), guard.code_remaining())
    };
    save_pairing(None, None).await;
    json!({ "ok": true, "code": code, "remaining_secs": remaining })
}

/// 电脑端「踢掉设备」：只清 token，码保持不动（方便同一台手机重连）。
pub async fn kick() -> Value {
    {
        let pairing = shared();
        let mut guard = pairing.lock().unwrap();
        guard.token = None;
        guard.remote = None;
    }
    save_pairing(None, None).await;
    json!({ "ok": true })
}

/// **唯一一份**配对状态：桌面端（`status`/`regenerate`/`kick`）和 HTTP 服务共用它。
///
/// 2026-12-01 踩过的坑：一开始桌面读全局 static、HTTP 读 `AppState` 里的 Arc，
/// 结果是两份独立状态 —— 桌面显示的码和服务端认的码对不上，配对永远失败。
fn shared() -> Arc<Mutex<Pairing>> {
    use std::sync::OnceLock;
    static P: OnceLock<Arc<Mutex<Pairing>>> = OnceLock::new();
    P.get_or_init(|| Arc::new(Mutex::new(Pairing::new())))
        .clone()
}

/// 把配对结果写进 `library.db`（失败只打日志 —— 存不下不该影响本次配对）。
async fn save_pairing(token: Option<&str>, remote: Option<&str>) {
    let Ok(pool) = crate::db::library_pool().await else {
        eprintln!("[mobile] 配对状态没存下来（库打不开）");
        return;
    };
    let t = token.unwrap_or("");
    let r = remote.unwrap_or("");
    if let Err(e) = crate::db::set_config(&pool, CFG_TOKEN, t).await {
        eprintln!("[mobile] 存 token 失败：{e}");
    }
    if let Err(e) = crate::db::set_config(&pool, CFG_REMOTE, r).await {
        eprintln!("[mobile] 存设备信息失败：{e}");
    }
}

/// 启动时恢复上次的配对（有就恢复，并把当前码作废 —— 免得界面显示一个假有效的码）。
async fn restore_pairing() {
    let Ok(pool) = crate::db::library_pool().await else {
        return;
    };
    let tok = crate::db::get_config(&pool, CFG_TOKEN)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    if tok.trim().is_empty() {
        return;
    }
    let rem = crate::db::get_config(&pool, CFG_REMOTE)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let pairing = shared();
    let mut guard = pairing.lock().unwrap();
    guard.token = Some(tok.trim().to_string());
    guard.remote = if rem.trim().is_empty() {
        None
    } else {
        Some(rem)
    };
    // 已经配过对了，这一枚码就不该再能用
    guard.fails = MAX_FAILS;
    eprintln!("[mobile] 已恢复上次的配对，手机不用重新输码");
}

/// 路由表（抽出来是为了测试：测试用随机端口起一份，不碰真实端口）。
pub(crate) fn router() -> Router {
    Router::new()
        .route("/m", get(page))
        .route("/m/", get(page))
        .route("/m/api/health", get(health))
        .route("/m/api/pair", post(pair))
        .route("/m/api/stories", get(stories))
        .route("/m/api/story/{id}/nodes", get(story_nodes))
        .route("/m/api/story/{id}/node/{nid}/messages", get(node_messages))
}

/// 启动 HTTP 服务（后台 task，失败只打日志、不影响桌面正常用）。
pub async fn start() {
    // 先恢复上次配对：重启后手机不该被迫重输码
    restore_pairing().await;
    let app = router();

    // 2026-12-01：绑 0.0.0.0 —— 手机要能从局域网连进来。
    // 安全性靠配对码（5 分钟 + 错 3 次作废）兜底，不是靠"只绑本机"。
    let addr = SocketAddr::from(([0, 0, 0, 0], PORT));
    match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => {
            eprintln!("[mobile] 手机端服务已启动：http://{}:{PORT}/m", lan_ip());
            eprintln!(
                "[mobile] 配对码 = {}（{} 分钟内有效）",
                status()["code"].as_str().unwrap_or("?"),
                CODE_TTL.as_secs() / 60
            );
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

/// 配对：`{"code":"123456"}` → 成功给 token。
///
/// 已配对过 → 403（用户定的"锁定"：不给第二次机会，除非电脑重新生成）。
async fn pair(body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let given = body
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    let pairing = shared();
    let mut guard = pairing.lock().unwrap();

    if guard.token.is_some() {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "已经配对过了。要换设备请在电脑上点「重新生成」" })),
        )
            .into_response();
    }
    if !guard.code_alive() {
        return (
            StatusCode::GONE,
            Json(json!({
                "ok": false,
                "error": if guard.fails >= MAX_FAILS { "错误次数太多，码已作废" } else { "码已过期" }
            })),
        )
            .into_response();
    }
    if given != guard.code {
        guard.fails += 1;
        let left = MAX_FAILS.saturating_sub(guard.fails);
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": format!("码不对，还能试 {left} 次") })),
        )
            .into_response();
    }

    // 成功：发 token、记下设备
    let token = uuid::Uuid::new_v4().to_string();
    let remote = format!("已配对 · {}", now_label());
    guard.token = Some(token.clone());
    guard.remote = Some(remote.clone());
    drop(guard);
    // 持久化丢给后台任务：`std::sync::MutexGuard` 和 `await` 不能共存（future 会不是 Send），
    // 而"存不存得下"本来就不该阻塞这次配对响应。
    let (t, r) = (token.clone(), remote.clone());
    tokio::spawn(async move {
        save_pairing(Some(&t), Some(&r)).await;
    });
    (StatusCode::OK, Json(json!({ "ok": true, "token": token }))).into_response()
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "ok": false, "error": "没配对或 token 不对" })),
    )
        .into_response()
}

/// 故事列表（只读，要 token）。
async fn stories(headers: HeaderMap) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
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

/// 本机在局域网里的地址（手机要输这个）。
///
/// ## 为什么不是一个简单的"探测默认路由"
///
/// 2026-12-02 改：原来的实现只有"UDP connect 8.8.8.8 读出口地址"一招，
/// 它在**「电脑开热点、手机连热点」**这个最推荐的拓扑下会指错 —— 那时电脑的默认路由
/// 可能还挂在原来的 WLAN 上，而手机该连的是热点那块网卡（Windows ICS 固定 `192.168.137.1`）。
/// 更糟：电脑完全没网时 `connect` 会失败，直接退回 127.0.0.1，手机连都连不上 ——
/// 可我们这服务**本来就不需要互联网**（见设计文档 §2）。
///
/// ## 现在的顺序
///
/// 1. **热点优先**：Windows ICS 的 AP 地址固定是 `192.168.137.1`。用 `bind` 试一下就知道本机有没有这个地址
///    （绑得上 = 有），有就优先给它 —— 这是最稳的拓扑，中间没有第三方设备能拦。
/// 2. 否则退回"默认路由那块网卡"（能上网的普通场景）。
/// 3. 都不行 → `127.0.0.1`（界面会提示"没检测到局域网地址"）。
///
/// 仍**不支持**多网卡枚举出候选列表（有 WLAN + 有线 + 虚拟机网卡时只会挑一个），
/// 这是设计文档 §2 情况 G 记的已知限制。
fn lan_ip() -> String {
    use std::net::UdpSocket;
    // ① 热点：Windows ICS 给 AP 固定分配 192.168.137.1
    if UdpSocket::bind("192.168.137.1:0").is_ok() {
        return "192.168.137.1".to_string();
    }
    // ② 默认路由那块网卡（不发包，只让系统选出口）
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

/// 某个故事的时间线节点（只读，要 token）。
async fn story_nodes(headers: HeaderMap, Path(id): Path<String>) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    match crate::timeline::list_timeline_nodes(&id).await {
        Ok(nodes) => Json(json!({ "ok": true, "nodes": nodes })).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取节点失败：{e}") })),
        )
            .into_response(),
    }
}

/// 某个节点的消息（只读，要 token）。
async fn node_messages(headers: HeaderMap, Path((id, nid)): Path<(String, i64)>) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    match crate::timeline::list_messages(&id, nid).await {
        Ok(msgs) => Json(json!({ "ok": true, "messages": msgs })).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取消息失败：{e}") })),
        )
            .into_response(),
    }
}

/// token 校验（不依赖 `AppState`，因为状态在全局唯一一份）。
fn token_ok_global(headers: &HeaderMap) -> bool {
    let pairing = shared();
    let guard = pairing.lock().unwrap();
    let Some(expected) = guard.token.as_ref() else {
        return false;
    };
    headers
        .get("x-token")
        .and_then(|v| v.to_str().ok())
        .map(|got| got == expected)
        .unwrap_or(false)
}

fn now_label() -> String {
    // 不引时间库：用系统时间戳换算成本地时分（够看）
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let local = secs + 8 * 3600; // Asia/Shanghai，先写死（显示用）
    let h = (local / 3600) % 24;
    let m = (local / 60) % 60;
    format!("{h:02}:{m:02}")
}

// ===== 桌面端用的命令（把配对状态暴露给设置页） =====

/// 读配对状态：码、剩余秒数、是否已配对、已连设备。
#[tauri::command]
pub fn mobile_status() -> serde_json::Value {
    status()
}

/// 重新生成码：换码并**踢掉已连设备**（用户点这个就是要换手机）。
#[tauri::command]
pub async fn mobile_regenerate() -> serde_json::Value {
    regenerate().await
}

/// 只踢设备、保留当前码（同一台手机重连时用）。
#[tauri::command]
pub async fn mobile_kick() -> serde_json::Value {
    kick().await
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

    /// 只读边界：写操作/删库/Key 这些**根本没有路由**。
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

    #[tokio::test]
    async fn stories_requires_token() {
        let base = spawn_test_server().await;
        let r = reqwest::get(format!("{base}/m/api/stories")).await.unwrap();
        assert_eq!(r.status(), 401, "没配对就必须 401");
    }

    /// 码不对 → 401；错满 3 次 → 作废（再试就是 410）。
    /// 看剧情也得有 token：节点和消息跟故事列表同级，不能漏。
    #[tokio::test]
    async fn story_routes_require_token() {
        let base = spawn_test_server().await;
        for path in ["/m/api/story/5/nodes", "/m/api/story/5/node/1/messages"] {
            let r = reqwest::get(format!("{base}{path}")).await.unwrap();
            assert_eq!(r.status(), 401, "{path} 没 token 必须 401");
        }
    }

    #[tokio::test]
    async fn wrong_code_locks_out_after_three_tries() {
        let base = spawn_test_server().await;
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap();
        let url = format!("{base}/m/api/pair");
        for i in 1..=3 {
            let r = client
                .post(&url)
                .json(&serde_json::json!({ "code": "000000" }))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 401, "第 {i} 次错码应 401");
        }
        let r = client
            .post(&url)
            .json(&serde_json::json!({ "code": "000000" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 410, "错满 3 次后应作废（410）");
    }
}
