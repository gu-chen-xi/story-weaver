// 手机端页面守卫（2026-12-02 立，2026-12-07 改成"独立目录 + 分屏模块"）。
//
// 为什么需要它：手机页的脚本是**编译期拼进 HTML** 的（`src-tauri/mobile-ui/` 下的文件），
// `tsc` 扫不到、Rust 编译也不解析字符串内容。一个正则写错 → 整个 `<script>` 解析失败 →
// 页面只剩 header（用户看到白屏），而服务端日志、HTTP 状态码全都正常（200）。
// 实测踩过一次：`line.match(/^\[([^\]]+)\](/)` 里多写了一对字符（E-UI-37）。
//
// 2026-12-07 又踩到一条：故事列表屏也挂着输入条（E-UI-39）—— 输入条本该只在剧情屏。
// 所以除了语法，还要守"哪一屏有输入条"这个不变量。

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const UI_DIR = path.join(__dirname, "..", "src-tauri", "mobile-ui");

/** 屏模块（按文件名前缀排序 —— 和 Rust 的拼装顺序一致）。 */
function jsModules() {
  const dir = path.join(UI_DIR, "js");
  return fs
    .readdirSync(dir)
    .filter((f) => f.endsWith(".js"))
    .sort()
    .map((f) => ({ name: f, src: fs.readFileSync(path.join(dir, f), "utf8") }));
}

test("手机页：所有屏模块拼起来必须能编译（防白屏）", () => {
  const mods = jsModules();
  assert.ok(mods.length >= 5, `手机端 JS 模块太少，目录被搬坏了？${mods.map((m) => m.name)}`);
  // 必须**拼起来**编译：跨文件重名（两个顶层 const 同名）只有拼装后才暴露
  assert.doesNotThrow(
    () => new Function(mods.map((m) => m.src).join("\n")),
    "手机端脚本拼起来有语法错误 —— 整页 JS 会一行都不执行，用户只看到白屏",
  );
});

test("手机页：不许用 innerHTML（剧情是用户数据）", () => {
  for (const m of jsModules()) {
    assert.ok(
      !/\.innerHTML\s*=/.test(m.src) && !/\.outerHTML\s*=/.test(m.src),
      `${m.name} 里写了 innerHTML/outerHTML —— 剧情正文必须走 textContent`,
    );
  }
});

test("手机页：输入条只能出现在剧情屏", () => {
  const html = fs.readFileSync(path.join(UI_DIR, "index.html"), "utf8");
  const start = html.indexOf('id="scr-chat"');
  assert.ok(start > 0, "壳里找不到剧情屏 #scr-chat");
  const end = html.indexOf("</section>", start);
  assert.ok(end > start, "剧情屏没有正常收尾");
  const chat = html.slice(start, end);
  assert.ok(chat.includes('id="composer"'), "输入条必须放在剧情屏（#scr-chat）里面");

  const outside = html.slice(0, start) + html.slice(end);
  assert.ok(
    !outside.includes('id="composer"') && !outside.includes('id="input"'),
    "剧情屏之外不该有输入条 —— 故事列表 / 天列表都只展示（E-UI-39）",
  );
});

test("手机页：文案不能说「只读 / 不能发消息」", () => {
  const html = fs.readFileSync(path.join(UI_DIR, "index.html"), "utf8");
  assert.ok(!html.includes("不能发消息"), "页面已经能发消息了，别再写「不能发消息」");
  assert.ok(html.includes("生成在电脑上跑"), "必须告诉用户：生成是在电脑上跑的");
});
