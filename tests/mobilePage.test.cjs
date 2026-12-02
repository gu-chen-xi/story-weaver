// 手机端页面守卫（2026-12-02）。
//
// 为什么需要它：手机页的脚本是**内联在 HTML 里的**，`tsc` 扫不到、Rust 编译也不管，
// 一个正则写错就会让整个 `<script>` 解析失败 —— 页面上只剩 header，用户看到的是"白屏"，
// 而**服务端日志、HTTP 状态码全都正常**（200、内容也返回了）。实测踩过一次：
// `line.match(/^\[([^\]]+)\](/)` 里多写了一对字符，整页 JS 一行都没执行。
//
// 这条守卫做两件事：
// 1. 用 `new Function` 把脚本**编译**一遍（只解析、不执行），语法错立刻红；
// 2. 禁止 `innerHTML`：手机页要把剧情正文渲染进 DOM，而剧情是用户数据 ——
//    里面出现 `<img onerror=...>` 也不能被当 HTML 执行（桌面那边用 textContent，手机页同理）。

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const PAGE = path.join(__dirname, "..", "src-tauri", "src", "mobile_page.html");

function readScript() {
  const html = fs.readFileSync(PAGE, "utf8");
  const m = html.match(/<script>([\s\S]*?)<\/script>/);
  assert.ok(m, "手机页里没有 <script> 块");
  return m[1];
}

test("手机页：内联脚本语法必须能编译（防白屏）", () => {
  const js = readScript();
  assert.doesNotThrow(
    () => new Function(js),
    "手机页内联脚本有语法错误 —— 整页 JS 会一行都不执行，用户只看到白屏",
  );
});

test("手机页：不许用 innerHTML（剧情是用户数据）", () => {
  const js = readScript();
  assert.ok(
    !/\.innerHTML\s*=/.test(js) && !/\.outerHTML\s*=/.test(js),
    "手机页不许写 innerHTML —— 剧情正文必须走 textContent，否则用户数据里的标签会被执行",
  );
});

test("手机页：只读边界要有可见说明", () => {
  const html = fs.readFileSync(PAGE, "utf8");
  assert.ok(html.includes("只读"), "页面必须让用户看到「只读」这个事实");
});
