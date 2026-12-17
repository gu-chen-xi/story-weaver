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
  // 2026-12-15：引号台词的说话人推断要拿到角色名（和桌面 parseScriptBlocks 的 charNames 一致）
  assert.ok(chat.includes("/characters"), "40-chat.js 必须拉角色名（/characters）");
  assert.ok(chat.includes("parseScriptBlocks(body, state.charNames)"), "parseScriptBlocks 必须传角色名");
});

// 2026-12-15 实机反馈：点输入框会触发 iOS 自动放大、收起键盘后还停在放大状态。
// 修法 = 输入框字号 ≥ 16px（iOS 不对 ≥16px 的输入框自动放大）+ touch-action + gesture 拦截。
// 注意：viewport 的 maximum-scale / user-scalable 已被实机否定（整页显得大一点点），别再写回去。
test("手机页：禁止页面被放大（输入框 16px + touch-action + gesture 拦截）", () => {
  const html = fs.readFileSync(path.join(UI_DIR, "index.html"), "utf8");
  assert.ok(html.includes("width=device-width, initial-scale=1"), "viewport 要有 width=device-width, initial-scale=1");
  assert.ok(!html.includes("maximum-scale"), "viewport 不要写 maximum-scale（实机：界面会显得大一点点）");
  assert.ok(!html.includes("user-scalable=no"), "viewport 不要写 user-scalable=no（同上）");
  const css = fs.readFileSync(path.join(UI_DIR, "app.css"), "utf8");
  const inputRule = css.match(/#input\s*\{[^}]*\}/);
  assert.ok(inputRule, "找不到 #input 样式");
  assert.ok(
    /font-size:\s*16px/.test(inputRule[0]),
    "#input 字号必须 ≥16px —— 否则 iOS 聚焦输入框会自动放大页面",
  );
  assert.ok(css.includes("touch-action: manipulation"), "要禁双击缩放（touch-action: manipulation）");
  const boot = fs.readFileSync(path.join(UI_DIR, "js", "90-boot.js"), "utf8");
  assert.ok(boot.includes("gesturestart"), "iOS 双指缩放要靠 gesturestart 拦截（Safari 忽略 user-scalable）");
});

// 2026-12-15 实机反馈的三件事：切后台回来不刷新（问题五）、断网没提示（问题六）、
// 电脑在别的天生成时手机当前屏也被画了流式（问题四）。
test("手机页：回前台要重拉、SSE 常驻、只画自己那天的流", () => {
  const boot = fs.readFileSync(path.join(UI_DIR, "js", "90-boot.js"), "utf8");
  assert.ok(boot.includes("visibilitychange"), "要监听 visibilitychange —— 回前台补拉/重连");
  assert.ok(boot.includes("pageshow"), "pageshow 也要（bfcache 返回）");
  const core = fs.readFileSync(path.join(UI_DIR, "js", "00-core.js"), "utf8");
  const showView = core.match(/function showView\(name\) \{[\s\S]*?\n\}/);
  assert.ok(showView, "找不到 showView");
  assert.ok(
    !showView[0].includes("closeEvents()"),
    "showView 不能在离开剧情屏时 closeEvents —— SSE 要常驻，否则列表屏断网没有提示",
  );
  const stories = fs.readFileSync(path.join(UI_DIR, "js", "20-stories.js"), "utf8");
  assert.ok(stories.includes("connectEvents()"), "配对进列表屏就要连 SSE");
  const chat = fs.readFileSync(path.join(UI_DIR, "js", "40-chat.js"), "utf8");
  assert.ok(chat.includes("isMyStream("), "手机只画属于当前节点的那份流（Start 带 storyId/nodeId）");
  assert.ok(chat.includes("state.pendingText"), "被拒/失败要把刚发的那句回填输入框");
  assert.ok(chat.includes("addEventListener('changed'"), "要监听 changed —— 桌面删/改消息后手机重拉（E-UI-49）");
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

// 2026-12-17：手机端配色（app.css 的 :root）是从桌面 theme.ts 的 T 抄过来的（不是共享源）。
// 守起来：两边同名 token 的值必须一致 —— 改桌面忘了手机就红（反过来也一样，改手机时看这里）。
test("手机端配色要跟桌面经典色板对齐（app.css :root ↔ theme.ts T）", () => {
  const css = fs.readFileSync(path.join(UI_DIR, "app.css"), "utf8");
  const rootBlock = (css.match(/:root\s*\{([\s\S]*?)\}/) || [])[1];
  assert.ok(rootBlock, "app.css 里找不到 :root 色板");
  const cssVars = {};
  for (const m of rootBlock.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/g)) cssVars[m[1]] = m[2].trim();

  const themeSrc = fs.readFileSync(path.join(__dirname, "..", "src", "theme.ts"), "utf8");
  const start = themeSrc.indexOf("export const T = {");
  const end = themeSrc.indexOf("\n};", start);
  assert.ok(start >= 0 && end > start, "theme.ts 里解析不到 T 色板");
  const tokens = {};
  for (const m of themeSrc.slice(start, end).matchAll(/^\s{2}(\w+):\s*"([^"]+)"/gm)) tokens[m[1]] = m[2];

  // app.css 的 CSS 变量 → theme.ts 的 token 名
  const MAP = {
    "--win": "win", "--panel": "panel", "--line": "line", "--fill": "fill",
    "--text1": "text1", "--text2": "text2", "--text3": "text3",
    "--accent": "accent", "--on-accent": "onAccent",
    "--ok": "ok", "--danger": "danger", "--info": "info",
  };
  for (const [cssName, token] of Object.entries(MAP)) {
    assert.ok(cssName in cssVars, `app.css :root 少了 ${cssName}`);
    assert.equal(
      cssVars[cssName], tokens[token],
      `app.css ${cssName} 与 theme.ts T.${token} 不一致（应改一起改：手机色板是从桌面 T 抄的）`,
    );
  }
  assert.deepEqual(
    Object.keys(cssVars).sort(), Object.keys(MAP).sort(),
    "app.css :root 出现了守卫没登记的变量 —— 加色要同步登记 MAP 并跟 theme.ts 对齐",
  );
});
