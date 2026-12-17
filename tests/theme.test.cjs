// 外观主题守卫（2026-12-17）：三套色板（经典 / 温馨 / 大肥鱼蓝）的结构与对比度。
//
// 为什么要测：
//   ① 新主题**只许动**背景 / 表面 / 文字那组 token —— accent（品牌橙）等是经典值，
//      组件里还有按经典橙写的 rgba 暖色配方，换了会半橙半蓝；
//   ② 换主题后文字对比度不能比经典差（否则深色底上字看不清）；
//   ③ applyTheme 能把 T 改对、回经典能复原（防漏 Object.assign 某几个字段）。

const test = require("node:test");
const assert = require("node:assert/strict");
const theme = require("../.tmp/fe-tests/src/theme.js");

test("三套主题都在：经典 / 温馨 / 大肥鱼蓝", () => {
  assert.deepEqual(theme.THEMES.map((t) => t.id), ["classic", "warm", "blue"]);
  for (const id of ["warm", "blue"]) assert.equal(typeof theme.THEME_OVERRIDES[id], "object");
});

test("新主题只动背景 / 表面 / 文字那组 token（不动 accent / 语义色）", () => {
  const allowed = new Set([
    "win", "inset", "fill", "panel", "raise", "panel2", "lineSoft", "panel3", "line", "lineStrong",
    "text1", "text2", "text3", "aiBubble",
  ]);
  for (const [id, ov] of Object.entries(theme.THEME_OVERRIDES)) {
    for (const k of Object.keys(ov)) {
      assert.ok(k in theme.T, `${id}.${k} 不是 T 的 token（拼错了？）`);
      assert.ok(allowed.has(k), `${id}.${k} 不在「背景 / 文字」允许组里 —— 新主题不改 accent / 语义色`);
    }
  }
});

test("applyTheme：切换改 T 的值，回经典复原；accent 始终是经典值", () => {
  const base = { ...theme.T };
  theme.applyTheme("warm");
  assert.equal(theme.T.win, theme.THEME_OVERRIDES.warm.win);
  assert.equal(theme.T.accent, base.accent);
  assert.equal(theme.currentThemeId(), "warm");
  theme.applyTheme("blue");
  assert.equal(theme.T.win, theme.THEME_OVERRIDES.blue.win);
  assert.notEqual(theme.T.win, theme.THEME_OVERRIDES.warm.win);
  assert.equal(theme.T.accent, base.accent);
  theme.applyTheme("classic");
  assert.deepEqual({ ...theme.T }, base);
  assert.equal(theme.currentThemeId(), "classic");
});

function lum(hex) {
  const h = hex.replace("#", "");
  const rgb = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const f = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(rgb[0]) + 0.7152 * f(rgb[1]) + 0.0722 * f(rgb[2]);
}
function contrast(a, b) {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

test("两套新主题的文字对比度不低于经典", () => {
  const base = { ...theme.T };
  const c0 = { t1: contrast(base.text1, base.win), t2: contrast(base.text2, base.win), t3: contrast(base.text3, base.win) };
  for (const id of ["warm", "blue"]) {
    theme.applyTheme(id);
    assert.ok(contrast(theme.T.text1, theme.T.win) >= c0.t1, `${id} text1 对比度比经典差`);
    assert.ok(contrast(theme.T.text2, theme.T.win) >= c0.t2, `${id} text2 对比度比经典差`);
    assert.ok(contrast(theme.T.text3, theme.T.win) >= c0.t3, `${id} text3 对比度比经典差`);
  }
  theme.applyTheme("classic");
});
