// 从 `generate_stream.rs` 拆出的测试模块（第一波「只搬测试」，逻辑未改）。
//
// 模块路径仍是 `generate_stream::stream_guards` —— 因为 `generate_stream.rs` + `generate_stream/` 目录是 Rust 标准布局，
// 所以本文件里的 `use super::*` 依然指向 `generate_stream`，一行都不用改写。

use super::absorb_usage;

const SRC: &str = include_str!("../generate_stream.rs");

/// 超时常量必须存在且被真正使用（不能只定义不用）
#[test]
fn timeouts_are_defined_and_used() {
    assert!(
        SRC.contains("GEN_CONNECT_TIMEOUT_SECS"),
        "缺少连接/首字节超时常量"
    );
    assert!(
        SRC.contains("GEN_STREAM_IDLE_TIMEOUT_SECS"),
        "缺少流式空闲超时常量"
    );
    // send 必须被 timeout 包住
    let send_at = SRC
        .find(".send(),")
        .or_else(|| SRC.find(".send()"))
        .expect("找不到 send()");
    let before = &SRC[..send_at];
    assert!(
        before
            .rfind("tokio::time::timeout")
            .map(|i| send_at - i < 800)
            .unwrap_or(false),
        "请求发送必须包在 tokio::time::timeout 里（否则上游半开时永远不返回）"
    );
    // 客户端必须带 connect_timeout
    assert!(
        SRC.contains(".connect_timeout("),
        "HTTP 客户端必须设置 connect_timeout"
    );
    // 注意：这个字符串**不能直接字面量写在本测试里** —— 否则断言会匹配到自己的源码。
    // 用拼接构造出待查串，再按行扫（注释行除外）。
    let forbidden = ["reqwest::Client", "::new()"].concat();
    for (i, line) in SRC.lines().enumerate() {
        let code = line.trim();
        if code.starts_with("//") {
            continue;
        }
        // 拼接过的 needle 不会出现在本行自身，所以不会自匹配
        assert!(
            !code.contains(&forbidden),
            "第 {} 行又用回了无超时的客户端构造：{code}",
            i + 1
        );
    }
}

/// usage 采集（2026-10-28）：请求必须开 include_usage，解析必须真的吸收 usage，
/// 且成功入库后要回填 prompt_tokens / completion_tokens（否则校准永远是 0）。
#[test]
fn usage_is_requested_parsed_and_backfilled() {
    // 2026-11-01（3.13）之后有**两条链路**：云端 SSE 照旧开 include_usage；
    // 本地走原生 NDJSON，靠 done 块的 prompt_eval_count / eval_count 拿真实用量。
    assert!(
        SRC.contains("stream_options"),
        "云端请求里必须带 stream_options"
    );
    assert!(
        SRC.contains("include_usage"),
        "stream_options 必须开 include_usage"
    );
    assert!(
        SRC.contains("/api/chat"),
        "本地主对话必须走 Ollama 原生 /api/chat"
    );
    assert!(
        SRC.contains("num_ctx"),
        "原生请求必须带 options.num_ctx（兼容端点会忽略它）"
    );
    assert!(
        SRC.contains("prompt_eval_count") && SRC.contains("eval_count"),
        "本地用量必须读 done 块的 prompt_eval_count / eval_count"
    );
    assert!(
        SRC.contains("absorb_usage"),
        "SSE 解析必须调用 absorb_usage"
    );
    assert!(
        SRC.contains("absorb_stream_line"),
        "两条链路必须共用 absorb_stream_line"
    );
    // 旧的"先拼 stream_options 再删掉"写法不许回潮（等于告诉读者本地走兼容端点）
    assert!(
        !SRC.contains("o.remove(\"stream_options\")"),
        "旧的 stream_options 删除写法应已删掉，本地现在根本不拼它"
    );
    assert!(
        SRC.contains("UPDATE debug_requests SET prompt_tokens"),
        "成功后必须回填真实 usage"
    );
}

/// 「被拒之后改判」的协议出口**只许在一个地方给**（2026-11-01）：
/// 表白轮末尾的 stance_hint 已经在要〔态度:接受/拒绝〕，【关键记忆】再叠一条同款指令，
/// 模型就会写出两行一模一样的标记。所以调用点必须把"这一轮是不是表白轮"传进去。
#[test]
fn flip_hint_is_gated_by_the_stance_round() {
    assert!(
        SRC.contains("render_block_for"),
        "必须用带开关的 render_block_for"
    );
    assert!(
        SRC.contains("stance_kind.is_none()"),
        "表白轮不许再给一次协议出口"
    );
    assert!(!SRC.contains("render_block(&mems"), "别退回没有开关的版本");
}

/// absorb_usage 只认真正的 usage 对象：普通增量块（没有 usage / usage 为 null）不能清空已记的值。
#[test]
fn absorb_usage_reads_final_chunk_only() {
    let (mut pt, mut ct) = (0i64, 0i64);
    // 普通内容块：没有 usage 字段
    absorb_usage(
        &serde_json::json!({"choices":[{"delta":{"content":"她"}}]}),
        &mut pt,
        &mut ct,
    );
    assert_eq!((pt, ct), (0, 0));
    // 有些通道会给 usage: null
    absorb_usage(
        &serde_json::json!({"choices":[], "usage": null}),
        &mut pt,
        &mut ct,
    );
    assert_eq!((pt, ct), (0, 0));
    // 最后一块：choices 空、usage 有值
    absorb_usage(
        &serde_json::json!({"choices":[], "usage":{"prompt_tokens":1234,"completion_tokens":567}}),
        &mut pt,
        &mut ct,
    );
    assert_eq!((pt, ct), (1234, 567));
}
/// 循环里必须有取消检查 + 空闲超时
#[test]
fn stream_loop_checks_cancel_and_idle_timeout() {
    assert!(
        SRC.contains("gen_cancel::is_cancelled"),
        "流式循环缺少取消检查"
    );
    assert!(
        SRC.contains("GEN_STREAM_IDLE_TIMEOUT_SECS"),
        "流式循环缺少空闲超时引用"
    );
    assert!(
        SRC.contains("crate::gen_cancel::register"),
        "生成开始必须登记取消标志"
    );
    assert!(
        SRC.contains("crate::gen_cancel::finish"),
        "生成结束必须注销取消标志"
    );
}

/// 失败路径必须发事件（否则前端监听器永不注销 —— §5.3）
#[test]
fn failure_paths_emit_events() {
    for ev in ["chat-error", "chat-done", "chat-cancelled"] {
        assert!(SRC.contains(ev), "缺少事件 {ev}（前端要靠它注销监听器）");
    }
    // 2026-11-04：send 失败 / HTTP 429 走的是同一段重试循环，失败后的出口统一在
    // 「let resp = match sent」里 —— 那里必须发 chat-error（否则监听器不注销）。
    // 用"到下一个稳定锚点"切，不用 `exit + 1500` 这种字节窗口（中文单字节偏移会落到字符中间，
    // 一改上游字符串长度就 panic —— 2026-11-04 修失败分支时正好踩到）。
    let exit = SRC
        .find("let resp = match sent")
        .expect("找不到发送失败的统一出口");
    let stop = SRC[exit..]
        .find("use futures_util::StreamExt")
        .expect("找不到失败出口的结束锚点");
    let tail = &SRC[exit..exit + stop];
    assert!(
        tail.contains("chat-error"),
        "发送失败的分支必须发 chat-error 事件"
    );
}

/// 读到一半失败/被取消时：必须**保留已收到的部分并标记**，不能当成完整回复
#[test]
fn partial_stream_keeps_and_marks_content() {
    assert!(SRC.contains("stream_err"), "缺少读流错误的记录变量");
    assert!(SRC.contains("cancelled"), "缺少取消标记");
    // 2026-11-04：标记从「（⚠ 本段生成未完成…）」改成「〔失败原因〕…」，
    // 前端按这个标记渲染红色小字（views/StoryPanel.tsx failureOf）。
    assert!(
        SRC.contains("〔失败原因〕"),
        "部分内容入库时必须带明确标记（否则用户拿到被截断的正文却不知道）"
    );
}

/// 半截回复保存失败必须写日志，并把失败原因带回事件文案；不能静默丢掉用户已经看到的内容。
#[test]
fn partial_save_failure_is_not_silent() {
    assert!(
        SRC.contains("保存半截回复失败"),
        "半截回复 INSERT 失败必须留日志"
    );
    assert!(
        SRC.contains("半截回复保存失败："),
        "失败原因必须追加到 chat-error / chat-cancelled 的 detail"
    );
}

/// 调试记录的列名必须和 schema 一致（2026-11-04 实测踩过）。
///
/// 3.14 的重试重构里，失败出口那条 INSERT 把列名写成了 **Rust 变量名**（`total_tokens` / `chosen_n`），
/// 而表里叫 `estimated_tokens` / `n_used` —— `let _ = …execute()` 把 "no such column" 吞了，
/// 表现是"429/5xx 失败后请求快照里查不到这次请求"，不报错、不崩、几乎不可能靠手点发现。
#[test]
fn debug_insert_uses_schema_columns() {
    const NEEDLE: &str = "INSERT INTO debug_requests(";
    let mut checked = 0usize;
    let mut rest = SRC;
    while let Some(i) = rest.find(NEEDLE) {
        let after = &rest[i + NEEDLE.len()..];
        let end = after.find(')').expect("列清单没有右括号");
        let cols = &after[..end];
        checked += 1;
        assert!(
            cols.contains("estimated_tokens"),
            "列清单缺 estimated_tokens：{cols}"
        );
        assert!(cols.contains("n_used"), "列清单缺 n_used：{cols}");
        assert!(
            !cols.contains("total_tokens"),
            "total_tokens 是 Rust 变量，不是列名：{cols}"
        );
        assert!(
            !cols.contains("chosen_n"),
            "chosen_n 是 Rust 变量，不是列名：{cols}"
        );
        rest = &after[end..];
    }
    // 失败（发送失败 / 读到一半失败）与成功三条都在
    assert!(
        checked >= 3,
        "generate_stream.rs 里 debug_requests 插入应不少于 3 条，实际 {checked}"
    );

    // 反查 schema：这两个列名真的存在（防止有人把表改了却只改一边）
    const STORY_DB: &str = include_str!("../story_db.rs");
    assert!(
        STORY_DB.contains("estimated_tokens INTEGER"),
        "schema 里没有 estimated_tokens 列"
    );
    assert!(
        STORY_DB.contains("n_used          INTEGER"),
        "schema 里没有 n_used 列"
    );
}

/// 第五批（《现状说明》5.3）：**每个流式事件都必须带 requestId**。
///
/// 原来的事件是全局广播、不带请求编号 —— 多窗口 / 旧监听器残留 / 连发两次时，
/// 同一批增量会被多个气泡同时追加（表现为"正文重复 / 串行"）。
/// 这条守着"以后新增事件别忘了带编号"。
#[test]
fn every_emit_carries_request_id() {
    // **只扫生产代码**（本测试模块之前的部分）—— 否则断言里那个字面量会匹配到自己。
    let prod_end = SRC
        .find("mod stream_guards")
        .expect("找不到 stream_guards 模块起点");
    let prod = &SRC[..prod_end];
    let all: Vec<&str> = prod.lines().collect();
    let mut checked = 0;
    for (i, line) in all.iter().enumerate() {
        if !line.contains(".emit(") {
            continue;
        }
        checked += 1;
        let seg: String = all[i..(i + 5).min(all.len())].join("\n");
        assert!(
            seg.contains("requestId"),
            "第 {} 行的 emit 没有带 requestId：\n{seg}",
            i + 1
        );
    }
    assert!(checked >= 8, "应至少检查到 8 处 emit，实际 {checked}");
}

/// 2026-11-30：`Retry-After` 只认秒数；HTTP-date 与垃圾值一律 `None`（退回固定退避）。
/// 为什么不做 HTTP-date：要时间库，本项目没有；主流网关给的也都是秒数。
#[test]
fn retry_after_parses_seconds_only() {
    assert_eq!(super::parse_retry_after("30"), Some(30));
    assert_eq!(super::parse_retry_after(" 5 "), Some(5));
    assert_eq!(super::parse_retry_after("0"), Some(0));
    assert_eq!(
        super::parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT"),
        None
    );
    assert_eq!(super::parse_retry_after(""), None);
    assert_eq!(super::parse_retry_after("-3"), None);
    assert_eq!(super::parse_retry_after("abc"), None);
}
