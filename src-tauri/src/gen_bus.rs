//! 生成总线（`feat/ios-remote`，2026-12-02）。
//!
//! ## 为什么要有这一层
//!
//! 手机端要能"发一条消息并看到回复"，但生成**只能有一份** —— 否则同一条用户消息会生成两条回复、
//! 两端内容不一致时无法裁决、手机断线那次生成还得重做。
//!
//! 所以：**生成器是唯一真相，桌面和手机都是订阅者**。这个模块管三件事：
//!
//! 1. **状态**：现在有没有人在生成、谁发起的、requestId 是什么；
//! 2. **广播**：把 `start / delta / done / cancel / error` 推给所有订阅者（手机的 SSE 就订这个）；
//! 3. **并发裁决**：同一时间只允许一份生成，手机优先（规则见设计文档 §2）。
//!
//! ## 并发规则（改之前先读设计文档）
//!
//! | 此刻 | 谁发起 | 结果 |
//! |---|---|---|
//! | 空闲 | 任一 | 开始 |
//! | 桌面生成中 | **手机** | **取消桌面**（半截丢弃），手机开始 |
//! | 手机生成中 | **桌面** | **拒绝**（`PhoneBusy`，桌面据此禁用发送按钮） |
//! | 同一端重复 | 任一 | 拒绝（`AlreadyRunning`） |
//! | 同一条 `requestId` 再进来 | 任一 | **放行**（手机转发的桌面执行，归属不变） |
//!
//! ## 注意
//!
//! * 广播**没有历史**：晚连上的人收不到之前推过的 delta。这正是用户要的
//!   ——「刚连上时桌面正在生成就只看最终结果」（设计文档 §4 时刻 C）。
//! * `try_begin` 里会调 `gen_cancel::cancel`。两把锁的获取顺序固定为 **总线 → 取消表**，
//!   别处不要反过来（否则死锁）。

use std::sync::{Mutex, OnceLock};
use tokio::sync::broadcast;

/// 谁发起的这次生成
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Desktop,
    Phone,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Desktop => "desktop",
            Origin::Phone => "phone",
        }
    }
}

/// 广播出去的事件。字段名要和设计文档 §3.1 对齐（手机端按这些名字解）。
#[derive(Clone, Debug)]
pub enum Event {
    Start { origin: Origin, request_id: String },
    Delta { text: String },
    Done { message_id: i64 },
    Cancel { reason: Origin },
    Error { message: String },
}

impl Event {
    /// SSE 的 `event:` 名
    pub fn name(&self) -> &'static str {
        match self {
            Event::Start { .. } => "start",
            Event::Delta { .. } => "delta",
            Event::Done { .. } => "done",
            Event::Cancel { .. } => "cancel",
            Event::Error { .. } => "error",
        }
    }

    /// SSE 的 `data:` 载荷
    pub fn payload(&self) -> String {
        match self {
            Event::Start { origin, request_id } => {
                serde_json::json!({ "origin": origin, "requestId": request_id }).to_string()
            }
            Event::Delta { text } => serde_json::json!({ "text": text }).to_string(),
            Event::Done { message_id } => {
                serde_json::json!({ "messageId": message_id }).to_string()
            }
            Event::Cancel { reason } => serde_json::json!({ "reason": reason }).to_string(),
            Event::Error { message } => serde_json::json!({ "message": message }).to_string(),
        }
    }
}

/// 为什么被拒
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject {
    /// 手机正在生成 —— 桌面不能发
    PhoneBusy,
    /// 同一端已有生成在跑
    AlreadyRunning,
}

impl Reject {
    pub fn message(self) -> &'static str {
        match self {
            Reject::PhoneBusy => "手机正在发送，先等它说完",
            Reject::AlreadyRunning => "已经在生成了",
        }
    }
}

#[derive(Debug)]
struct Current {
    origin: Origin,
    request_id: String,
}

fn state() -> &'static Mutex<Option<Current>> {
    static S: OnceLock<Mutex<Option<Current>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

/// 广播通道。容量给 256 —— 一次生成的 delta 一般几十到几百个，
/// 订阅者跟不上时**丢最旧的**（宁可少几帧，也不阻塞生成器）。
fn tx() -> &'static broadcast::Sender<Event> {
    static T: OnceLock<broadcast::Sender<Event>> = OnceLock::new();
    T.get_or_init(|| broadcast::channel(256).0)
}

/// 订阅广播（手机 SSE 用）。**收不到订阅之前的历史**。
pub fn subscribe() -> broadcast::Receiver<Event> {
    tx().subscribe()
}

/// 当前是否有生成在跑（`hello` 事件用；不含内容，只报状态）。
pub fn running() -> Option<(Origin, String)> {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|c| (c.origin, c.request_id.clone()))
}

/// 尝试开始一次生成。规则见模块注释里的表。
///
/// **同一个 `request_id` 再进来是"同一条"，不是并发** —— 手机转发的消息就是这条路：
/// 手机 POST 时先在这里登记（要立刻把 id 回给手机，SSE / 停止都对着它），
/// 桌面收到 `mobile-send` 后拿**同一个 id** 再进一次（`Origin::Desktop`）。
/// 这种情况直接放行且**不改归属**（还是手机那条），否则会被判成 `AlreadyRunning`。
pub fn try_begin(origin: Origin, request_id: &str) -> Result<(), Reject> {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cur) = g.as_ref() {
        if cur.request_id == request_id {
            return Ok(());
        }
        match (cur.origin, origin) {
            // 手机赢：取消桌面那一份（半截不写库），然后让手机开始。
            // 锁顺序：总线 → 取消表（别处不要反过来）。
            (Origin::Desktop, Origin::Phone) => {
                crate::gen_cancel::cancel(&cur.request_id);
                let _ = tx().send(Event::Cancel {
                    reason: Origin::Phone,
                });
            }
            (Origin::Phone, Origin::Desktop) => return Err(Reject::PhoneBusy),
            _ => return Err(Reject::AlreadyRunning),
        }
    }
    *g = Some(Current {
        origin,
        request_id: request_id.to_string(),
    });
    let _ = tx().send(Event::Start {
        origin,
        request_id: request_id.to_string(),
    });
    Ok(())
}

/// 推一段增量（生成器每收到一个 chunk 调一次）。
///
/// **要带 `request_id`**：手机打断桌面之后，桌面的流还在把尾部 chunk 吐完 ——
/// 那些不该再推给手机（手机会看到"串台"的半个句子）。
pub fn push_delta(request_id: &str, text: &str) {
    if !is_mine(request_id) {
        return;
    }
    let _ = tx().send(Event::Delta {
        text: text.to_string(),
    });
}

/// 我还握着这份生成吗（没被手机接管、也没结束）。
fn is_mine(request_id: &str) -> bool {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .map(|c| c.request_id == request_id)
        .unwrap_or(false)
}

/// 清状态：**只有"我还是当前那份"才清**。
///
/// 返回 true 表示确实由我清掉了；false 表示我已被接管（手机打断了桌面），
/// 这时**什么都不能广播** —— 否则手机会收到一个属于桌面那次的 `done`。
fn release(request_id: &str) -> bool {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    let mine = g
        .as_ref()
        .map(|c| c.request_id == request_id)
        .unwrap_or(false);
    if mine {
        *g = None;
    }
    mine
}

/// 正常结束：清状态 + 广播落地后的消息 id。
pub fn finish(request_id: &str, message_id: i64) {
    if !release(request_id) {
        return;
    }
    let _ = tx().send(Event::Done { message_id });
}

/// 非正常结束（取消 / 失败）：清状态 + 广播原因（reason = 谁发起的这次生成）。
pub fn abort(request_id: &str) {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    let mine = g
        .as_ref()
        .map(|c| c.request_id == request_id)
        .unwrap_or(false);
    if !mine {
        return;
    }
    let reason = g.as_ref().map(|c| c.origin).unwrap_or(Origin::Desktop);
    *g = None;
    drop(g);
    let _ = tx().send(Event::Cancel { reason });
}

/// 失败：清状态 + 广播错误。
pub fn fail(request_id: &str, message: &str) {
    if !release(request_id) {
        return;
    }
    let _ = tx().send(Event::Error {
        message: message.to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试之间共享进程级状态，串起来跑。
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn clear() {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        *g = None;
    }

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn idle_starts_from_either_origin() {
        let _g = guard();
        clear();
        assert!(try_begin(Origin::Desktop, "t-d1").is_ok());
        assert_eq!(running().map(|(o, _)| o), Some(Origin::Desktop));
        clear();
        assert!(try_begin(Origin::Phone, "t-p1").is_ok());
        assert_eq!(running().map(|(o, _)| o), Some(Origin::Phone));
        clear();
    }

    #[test]
    fn phone_beats_desktop() {
        let _g = guard();
        clear();
        assert!(try_begin(Origin::Desktop, "t-d2").is_ok(), "桌面先开始");
        // 手机插进来：应成功，并且把桌面取消了
        assert!(
            try_begin(Origin::Phone, "t-p2").is_ok(),
            "手机应该能打断桌面"
        );
        assert_eq!(running().map(|(o, _)| o), Some(Origin::Phone));
        clear();
    }

    #[test]
    fn desktop_is_rejected_while_phone_runs() {
        let _g = guard();
        clear();
        assert!(try_begin(Origin::Phone, "t-p3").is_ok());
        assert_eq!(
            try_begin(Origin::Desktop, "t-d3"),
            Err(Reject::PhoneBusy),
            "手机在生成时桌面必须被拒（桌面据此禁用发送按钮）"
        );
        clear();
    }

    #[test]
    fn same_origin_twice_is_rejected() {
        let _g = guard();
        clear();
        assert!(try_begin(Origin::Phone, "t-p4").is_ok());
        assert_eq!(
            try_begin(Origin::Phone, "t-p4b"),
            Err(Reject::AlreadyRunning)
        );
        clear();
    }

    /// 手机打断桌面之后，桌面那次的收尾（finish/abort/push_delta）**不能**影响手机的状态。
    /// 这是最容易写错的地方：状态被清掉 → 手机上"正在生成"突然消失，或者收到别人的 done。
    #[tokio::test]
    async fn takeover_ignores_stale_finish() {
        let _g = guard();
        clear();
        let mut rx = subscribe();
        assert!(try_begin(Origin::Desktop, "t-d6").is_ok(), "桌面先开始");
        assert!(try_begin(Origin::Phone, "t-p6").is_ok(), "手机打断");
        // 桌面那次迟到的收尾：应当被忽略
        finish("t-d6", 999);
        abort("t-d6");
        push_delta("t-d6", "桌面的尾巴");
        // 状态必须还是手机那次
        assert_eq!(
            running(),
            Some((Origin::Phone, "t-p6".to_string())),
            "手机的状态不能被桌面的收尾清掉"
        );
        // 手机自己的收尾才生效
        finish("t-p6", 1000);
        assert_eq!(running(), None);
        clear();
    }

    /// 手机转发的消息：手机 POST 先登记 `(Phone, rid)`，桌面拿**同一个 rid** 再进一次。
    /// 这不是并发 —— 必须放行，而且归属不能被改写成 Desktop（否则 `is_mine` 判不过、
    /// 之后所有 delta/done 都会被丢，手机会整条流收不到，见 E-UI-38）。
    #[test]
    fn same_request_id_enters_twice_without_being_rejected() {
        let _g = guard();
        clear();
        assert!(try_begin(Origin::Phone, "t-fwd").is_ok());
        assert!(
            try_begin(Origin::Desktop, "t-fwd").is_ok(),
            "同一个 requestId 不能再被判成 AlreadyRunning"
        );
        assert_eq!(
            running(),
            Some((Origin::Phone, "t-fwd".to_string())),
            "归属应保持手机那条"
        );
        // 收尾也还是同一条：桌面这边 finish 之后状态必须清干净
        finish("t-fwd", 42);
        assert_eq!(running(), None);
        clear();
    }

    #[tokio::test]
    async fn delta_reaches_subscriber() {
        let _g = guard();
        clear();
        let mut rx = subscribe();
        assert!(try_begin(Origin::Phone, "t-p5").is_ok());
        push_delta("t-p5", "你好");
        // 第一条应该是 start
        let e1 = rx.recv().await.expect("应收到 start");
        assert_eq!(e1.name(), "start");
        let e2 = rx.recv().await.expect("应收到 delta");
        assert_eq!(e2.name(), "delta");
        finish("t-p5", 7);
        let e3 = rx.recv().await.expect("应收到 done");
        assert_eq!(e3.name(), "done");
        assert_eq!(running().map(|(o, _)| o), None, "结束后不该还占着");
        clear();
    }
}
