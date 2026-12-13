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
const os = require("node:os");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const UI_DIR = path.join(__dirname, "..", "src-tauri", "mobile-ui");
/** 桌面与手机端**共用**的模块（手机页编译期内联，桌面 TS 直接 import）。顺序同 Rust。 */
const SHARED_MODULES = [
  path.join(__dirname, "..", "src", "lib", "sensitiveShared.js"),
  path.join(__dirname, "..", "src", "lib", "messageBubbles.js"),
];

/** 屏模块（按文件名前缀排序 —— 和 Rust 的拼装顺序一致）。 */
function jsModules() {
  const dir = path.join(UI_DIR, "js");
  return fs
    .readdirSync(dir)
    .filter((f) => f.endsWith(".js"))
    .sort()
    .map((f) => ({ name: f, src: fs.readFileSync(path.join(dir, f), "utf8") }));
}

test("手机页：拼起来的脚本必须以 module 语法通过检查（防白屏）", () => {
  const mods = jsModules();
  assert.ok(mods.length >= 5, `手机端 JS 模块太少，目录被搬坏了？${mods.map((m) => m.name)}`);
  // 手机页是 `<script type="module">`：共享模块用 ESM `export`，所以**不能**用 new Function
  // （那是 script 语法），要按模块检查。顺序 = 共享模块在最前，然后文件名前缀。
  const source = [
    ...SHARED_MODULES.map((p) => fs.readFileSync(p, "utf8")),
    ...mods.map((m) => m.src),
  ].join("\n");
  const tmp = path.join(os.tmpdir(), `sw-mobile-page-${process.pid}.mjs`);
  fs.writeFileSync(tmp, source, "utf8");
  try {
    execFileSync(process.execPath, ["--check", tmp], { stdio: "pipe" });
  } catch (e) {
    const detail = e.stderr ? String(e.stderr) : String(e);
    assert.fail(`手机端脚本（含共享 module）有语法错误 —— 整页 JS 会一行都不执行：\n${detail}`);
  } finally {
    fs.rmSync(tmp, { force: true });
  }
});

test("手机端：消息泡必须走共享规则，不许自己再写一套", () => {
  const chat = fs.readFileSync(path.join(UI_DIR, "js", "40-chat.js"), "utf8");
  assert.ok(
    chat.includes("parseScriptBlocks("),
    "40-chat.js 必须调用共享的 parseScriptBlocks（分块规则只能有一份）",
  );
  assert.ok(
    chat.includes("cleanBubbleBody(") && chat.includes("maskSensitive"),
    "40-chat.js 必须用共享的 cleanBubbleBody + maskSensitive（协议标记/打码也不能各写一套）",
  );
  assert.ok(
    chat.includes("stripDirector("),
    "用户气泡必须剥掉〔导演指令〕前缀（桌面 stripDirector，共用同一份规则）",
  );
  // 旧实现自己写了两条正则：`/^\[[^\]]+\]/`（[角色名]台词）和 `/^（.*）$/`（整行动作）
  assert.ok(!chat.includes("[^\\]]"), "40-chat.js 里不该再有自己写的 [角色名] 正则");
  assert.ok(!chat.includes("^（"), "40-chat.js 里不该再有自己写的整行括号动作判断");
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

// 桌面「设置 → 📱 手机连接」里的说明也是用户能看到的 —— 手机能发消息之后，
// 这里曾经还写着「手机端是只读的…不能发消息」（2026-12-07 审计发现），
// 两套 UI 各写各的文案时最容易漏这一处。
test("桌面设置页：不能把手机说成只读", () => {
  const src = fs.readFileSync(
    path.join(__dirname, "..", "src", "views", "MobileConnect.tsx"),
    "utf8",
  );
  assert.ok(!src.includes("不能发消息"), "设置页仍说手机不能发消息 —— 手机早就能发了");
  assert.ok(!src.includes("手机端是<b>只读"), "设置页仍把手机说成只读");
  assert.ok(src.includes("也能发消息"), "设置页应说明手机能发消息（生成在电脑上跑）");
});
