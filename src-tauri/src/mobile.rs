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
//! ## 写边界
//!
//! 写操作只有「发消息」和「停止生成」两条路由（都走桌面生成链路）；
//! Key / 删库 / 改设定**根本没有路由** —— 没有路由就调不到，比"路由里判断一下"更难出漏。
//! 第一版是纯只读，2026-12-02 起加了这两条写路由。

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

/// 手机页（`src-tauri/mobile-ui/`，编译期拼成一个 HTML —— 不跟桌面那 36 个页面共用前端）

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

/// 配对状态（进程内；重启时 `restore_pairing()` 会从 `library.db` 恢复 token，
/// 所以重启后手机不用重新输码，只有当前这一枚配对码会作废）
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
        // 候选地址：第一个最可能对，界面可以列出来让用户挑（多网卡时的退路）
        "urls": lan_candidates()
            .iter()
            .map(|ip| format!("http://{ip}:{PORT}/m"))
            .collect::<Vec<_>>(),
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
        .route("/m/api/story/{id}/characters", get(story_characters))
        .route("/m/api/story/{id}/node/{nid}/messages", get(node_messages))
        .route("/m/api/events", get(events))
        .route("/m/api/story/{id}/node/{nid}/send", post(send_message))
        .route("/m/api/cancel", post(cancel_gen))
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

/// 手机端页面：**编译期**把 `mobile-ui/` 拼成一个 HTML。
///
/// 为什么拼成一个而不是分发多个文件：手机浏览器缓存很凶 —— 分文件会出现
/// "新的 html + 旧缓存的 js"，页面直接崩；拼成一次响应就没有版本错位。
/// 顺序 = 文件名前缀（00/10/20/30/40/90）；加文件要同步下面的列表（有测试守着）。
///
/// 这个目录**只管渲染**：数据、生成、写库全在电脑那边（见设计文档）。
fn page_html() -> &'static str {
    static PAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PAGE.get_or_init(|| {
        const JS: &[&str] = &[
            // 敏感词打码内核 + 消息泡规则：**桌面和手机端共用同一份源码**（纯 ESM，零依赖）。
            // 手机页是 module 脚本，内联在最前面 → 后面的屏代码直接用 `maskSensitive` / `cleanBubbleBody`。
            include_str!("../../src/lib/sensitiveShared.js"),
            include_str!("../../src/lib/messageBubbles.js"),
            include_str!("../mobile-ui/js/00-core.js"),
            include_str!("../mobile-ui/js/10-pair.js"),
            include_str!("../mobile-ui/js/20-stories.js"),
            include_str!("../mobile-ui/js/30-days.js"),
            include_str!("../mobile-ui/js/40-chat.js"),
            include_str!("../mobile-ui/js/90-boot.js"),
        ];
        let mut js = String::new();
        for part in JS {
            js.push_str(part);
            js.push('\n');
        }
        include_str!("../mobile-ui/index.html")
            .replace("/*__APP_CSS__*/", include_str!("../mobile-ui/app.css"))
            .replace("/*__APP_JS__*/", &js)
    })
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
        page_html(),
    )
}

async fn health() -> impl IntoResponse {
    // 2026-12-17：带上桌面的外观主题（configs 里的 ui.theme）→ 手机页据此换 CSS 变量
    let theme = match crate::db::library_pool().await {
        Ok(pool) => crate::db::get_config(&pool, "ui.theme")
            .await
            .ok()
            .flatten()
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    Json(json!({
        "ok": true,
        "app": "story-weaver",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": "read-only",
        "theme": theme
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

/// 本机在局域网里的**候选**地址，最可能对的排最前（手机要输其中一个）。
///
/// ## 顺序为什么是"默认路由优先、热点兜底"
///
/// 2026-12-02 第二次修正：前一版写成"热点优先"（有 `192.168.137.1` 就给它），
/// 结果**塘主连手机热点**时必然指错 —— Windows 热点的网卡地址常年挂在那里（即使热点没开），
/// `bind` 一试探就成功，于是返回 `192.168.137.1`，而手机在 `172.20.10.x` 网段上，根本连不通。
///
/// 现在的判据：
/// 1. **默认路由那块网卡**（`UDP connect` 只让系统选出口、不发包）——
///    电脑连手机热点 / 连路由器时，这**就是**手机所在的网段，最可靠。
/// 2. 只有**完全没有默认路由**（电脑没网、自己开热点）时才退回 `192.168.137.1`（Windows ICS 固定）。
/// 3. 都不行 → `127.0.0.1`（界面会提示"没检测到局域网地址"）。
///
/// 仍**不枚举全部网卡**（WLAN + 有线 + 虚拟机并存时只会给出一个），见设计文档 §2 情况 G。
fn lan_candidates() -> Vec<String> {
    use std::net::UdpSocket;
    let mut v: Vec<String> = Vec::new();

    // ① 默认路由那块网卡
    if let Ok(ip) = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
    {
        if ip != "127.0.0.1" {
            v.push(ip);
        }
    }

    // ② 没有任何默认路由时，才认为"电脑自己是热点"
    if v.is_empty() && UdpSocket::bind("192.168.137.1:0").is_ok() {
        v.push("192.168.137.1".to_string());
    }

    if v.is_empty() {
        v.push("127.0.0.1".to_string());
    }
    v
}

/// 首选地址（候选里的第一个）。
fn lan_ip() -> String {
    lan_candidates()
        .into_iter()
        .next()
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

/// 某个故事的时间线节点（只读，要 token）。
async fn story_nodes(headers: HeaderMap, Path(id): Path<String>) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    match crate::timeline::list_timeline_nodes(&id).await {
        Ok(nodes) => {
            // 2026-12-18：顺带把分支表带回去 → 手机天列表按分支分组（以前只打「分支」标）
            let branches = crate::branch::list_branches(&id).await.unwrap_or_default();
            Json(json!({ "ok": true, "nodes": nodes, "branches": branches })).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取节点失败：{e}") })),
        )
            .into_response(),
    }
}

/// 某个故事的角色名（只读，要 token）。
///
/// 为什么手机需要：消息泡里「“台词”」没有 `[名字]` 前缀时，要靠**已知角色名**去推断说话人
/// （`parseScriptBlocks` 的 `charNames` 参数）—— 桌面传的是角色库，手机传空数组的话
/// 会退回 "AI"（2026-12-15 实机反馈：321 第 1 天台词名字变成 AI）。
/// 只给名字，不给别的字段。
async fn story_characters(headers: HeaderMap, Path(id): Path<String>) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    match crate::characters::list_characters(&id).await {
        Ok(chars) => Json(json!({
            "ok": true,
            "characters": chars.into_iter().map(|c| json!({ "name": c.name })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取角色失败：{e}") })),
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
        Ok(msgs) => {
            // 诊断（2026-12-16）：手机每次 reload（changed / hello / done 后）都会来这里拉一次。
            // 和 "[mobile] changed 广播" 的时间戳对比 → 看"同步延迟"是在 SSE 送达还是手机处理。
            crate::trace_ts(&format!(
                "[mobile] GET messages story={id} node={nid} n={}",
                msgs.len()
            ));
            Json(json!({ "ok": true, "messages": msgs })).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("读取消息失败：{e}") })),
        )
            .into_response(),
    }
}

/// SSE 连接被丢掉时打一条日志（客户端断开 / hyper 把流丢掉 → Drop）。
struct SseLogGuard;
impl Drop for SseLogGuard {
    fn drop(&mut self) {
        crate::trace_ts("[mobile] SSE 断开");
    }
}

// ===== 生成：SSE + 发送 + 取消（feat/ios-remote，2026-12-02） =====

/// 手机订阅生成事件（SSE）。连上先收一条 `hello` 报状态，之后是增量。
///
/// 注意：广播**没有历史** —— 订阅之前推过的 delta 收不到。这正是设计文档 §4 时刻 C 要的
/// 「刚连上时电脑正在生成，就只看最终结果」。
async fn events(
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    // EventSource 不能自定义 header，所以 SSE 允许 `?token=` 传（同一个 token，只是换了个位置）
    let by_query = q.get("token").map(|v| token_ok_value(v)).unwrap_or(false);
    if !token_ok_global(&headers) && !by_query {
        return unauthorized();
    }
    let hello = match crate::gen_bus::running() {
        Some((origin, request_id)) => {
            // 2026-12-15：带上 requestId（手机重连后「停止」还能取消这份）、storyId/nodeId
            // （手机据此判断正在跑的是不是自己正看的那天）
            let (story_id, node_id) = crate::gen_bus::running_node().unwrap_or_default();
            serde_json::json!({
                "state": "running",
                "origin": origin,
                "requestId": request_id,
                "storyId": story_id,
                "nodeId": node_id,
            })
        }
        None => serde_json::json!({ "state": "idle" }),
    };
    let first = stream::once(async move {
        Ok::<_, std::convert::Infallible>(
            SseEvent::default().event("hello").data(hello.to_string()),
        )
    });
    let rx = crate::gen_bus::subscribe();
    crate::trace_ts("[mobile] SSE 连上");
    let rest = stream::unfold((rx, SseLogGuard), |(mut rx, guard)| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    return Some((
                        Ok::<_, std::convert::Infallible>(
                            SseEvent::default().event(ev.name()).data(ev.payload()),
                        ),
                        (rx, guard),
                    ))
                }
                // 订阅者跟不上时丢帧继续（宁可少几帧，也别断流）
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    Sse::new(first.chain(rest))
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// 手机发一条消息。
///
/// **不由服务端生成**，而是把话递给桌面 WebView 去调现有生成命令 ——
/// 那样扮演谁 / 篇幅 / 约束这些参数全都现成，不会传错。
async fn send_message(
    headers: HeaderMap,
    Path((id, nid)): Path<(String, i64)>,
    body: Bytes,
) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let text = body
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "消息不能为空" })),
        )
            .into_response();
    }

    let request_id = uuid::Uuid::new_v4().to_string();
    // 并发裁决：任何一边在生成，另一边都不能发（2026-12-15：不再"手机赢"，先按停止再说）
    if let Err(rej) =
        crate::gen_bus::try_begin(crate::gen_bus::Origin::Phone, &request_id, &id, nid)
    {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "ok": false, "error": rej.message() })),
        )
            .into_response();
    }

    let Some(app) = crate::app_handle() else {
        crate::gen_bus::abort(&request_id);
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "ok": false, "error": "电脑上的软件没在运行" })),
        )
            .into_response();
    };
    let payload = json!({
        "storyId": id,
        "nodeId": nid,
        "text": text,
        "requestId": request_id,
    });
    if let Err(e) = app.emit("mobile-send", payload) {
        crate::gen_bus::abort(&request_id);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": format!("交给桌面失败：{e}") })),
        )
            .into_response();
    }

    // 兜底（E-UI-38 / E-UI-41）：这条消息桌面**一直没开始生成**时，别让总线永远挂着
    // （挂着 = 手机永远"正在生成"、再发永远 409）。判据用 gen_cancel 的登记表：
    // 真正开生成的第一件事就是 `register(request_id)`。
    // 2026-12-07 起 `mobile-send` 由 App 层常驻监听，所以"没人接"已经很少见 ——
    // 20 秒还等不到，多半是界面卡住/故事打不开，宁可撤回并说明，也不让手机干等。
    {
        let rid = request_id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
            let still_mine = crate::gen_bus::running()
                .map(|(_, r)| r == rid)
                .unwrap_or(false);
            if still_mine && !crate::gen_cancel::is_running(&rid) {
                crate::gen_bus::fail(
                    &rid,
                    "电脑 20 秒内没有开始生成（可能界面卡住了）—— 这条先撤回，稍后再发",
                );
            }
        });
    }

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "requestId": request_id })),
    )
        .into_response()
}

/// 手机点「停止」。桌面那边本来就能停，这里只是让手机也能停。
async fn cancel_gen(headers: HeaderMap, body: Bytes) -> Response {
    if !token_ok_global(&headers) {
        return unauthorized();
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let rid = body
        .get("requestId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let ok = crate::gen_cancel::cancel(&rid);
    Json(json!({ "ok": true, "cancelled": ok })).into_response()
}

/// 按"给定的 token 值"校验（SSE 用 query 传，因为 `EventSource` 不能带 header）。
fn token_ok_value(given: &str) -> bool {
    let pairing = shared();
    let guard = pairing.lock().unwrap();
    guard.token.as_ref().map(|t| t == given).unwrap_or(false)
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

    /// 手机页的拼装契约（2026-12-07）：`mobile-ui/js/` 里的每个屏模块都必须真的进了页面，
    /// 而且**顺序 = 文件名前缀**（00/10/20/30/40/90）。
    ///
    /// 为什么守着：拼装列表是手写的，漏一个文件不会报错 —— 页面上只是"少了一屏"，
    /// 或者某个函数突然 undefined（白屏）。这条测试让"加文件忘了登记"立刻红。
    #[test]
    fn page_inlines_every_mobile_ui_module_in_order() {
        let page = page_html();
        assert!(
            !page.contains("__APP_CSS__") && !page.contains("__APP_JS__"),
            "占位符没被替换（壳里还是 /*__APP_CSS__*/ 之类）"
        );
        assert!(page.contains("id=\"scr-chat\""), "手机页缺少剧情屏");

        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mobile-ui/js");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("读不到 {}：{e}", dir.display()))
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("js"))
            .collect();
        files.sort();
        assert!(
            files.len() >= 5,
            "手机端 JS 模块太少，是不是目录搬错了：{files:?}"
        );

        // 共享模块（桌面 + 手机同一份源码）必须在**所有屏模块之前**内联，而且各自只能出现一次 ——
        // 屏代码直接调 `cleanBubbleBody` / `parseScriptBlocks`，顺序错了就是 undefined。
        let shared: &[&str] = &[
            include_str!("../../src/lib/sensitiveShared.js"),
            include_str!("../../src/lib/messageBubbles.js"),
        ];
        let mut last = 0usize;
        for src in shared {
            assert_eq!(
                page.matches(src).count(),
                1,
                "共享模块在页面里出现了不止一次（或没出现）"
            );
            let at = page
                .find(src)
                .expect("页面里缺少共享模块 —— 手机端会退回自己的一套规则");
            assert!(
                at >= last,
                "共享模块的拼装顺序不对（sensitive 要在 bubbles 前面）"
            );
            last = at + 1;
        }

        for f in &files {
            let src = std::fs::read_to_string(f).unwrap_or_default();
            let at = page.find(&src).unwrap_or_else(|| {
                panic!(
                    "页面里没有 {} —— 忘了加进 page_html() 的 JS 列表？",
                    f.display()
                )
            });
            assert!(
                at >= last,
                "{} 的拼装顺序不对（应严格按文件名前缀排）",
                f.display()
            );
            last = at;
        }
    }

    /// 写边界：写路由只有 send / cancel；删库 / Key / 直接生成这些**根本没有路由**。
    #[tokio::test]
    async fn no_write_route_exists() {
        let base = spawn_test_server().await;
        for path in ["/m/api/delete_story", "/m/api/api_key", "/m/api/generate"] {
            let r = reqwest::get(format!("{base}{path}")).await.unwrap();
            assert_eq!(
                r.status(),
                404,
                "{path} 不该存在（手机端不提供删库/Key/直接生成路由，只有 send 与 cancel）"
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
    /// 候选地址永远不能为空（否则界面会显示空白，用户不知道该输什么）。
    #[test]
    fn lan_candidates_never_empty() {
        let v = lan_candidates();
        assert!(!v.is_empty(), "候选地址不能为空");
        assert!(
            v.iter().all(|ip| !ip.trim().is_empty()),
            "候选里不该有空串：{v:?}"
        );
    }
    /// 看剧情也得有 token：节点和消息跟故事列表同级，不能漏。
    #[tokio::test]
    async fn story_routes_require_token() {
        let base = spawn_test_server().await;
        for path in [
            "/m/api/story/5/nodes",
            "/m/api/story/5/characters",
            "/m/api/story/5/node/1/messages",
        ] {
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
