// 外观主题守卫（2026-12-17；二版：用户 theme-preview.html 的 4 套「新配色」）。
//
// 五套：经典（默认）/ 暖驼纸·浅 / 雾蓝纸·浅 / 炭褐夜·深 / 墨青夜·深。
// 守：① 主题 id 齐全；② 覆盖的 key 都是 T 里真实存在的 token（防拼错）；
//     ③ applyTheme 能切、回经典能复原；④ 主文字对比度达标（正文 ≥ 7，次文 ≥ 4.5，弱文 ≥ 3.5）；
//     ⑤ 一个界面只有一个强调色：没有第二套 accent 名字（accent2 映射为 accentHi，只是主按钮渐变终点）。

const test = require("node:test");
const assert = require("node:assert/strict");
const theme = require("../.tmp/fe-tests/src/theme.js");

test("五套主题都在：经典 / 暖驼纸 / 雾蓝纸 / 炭褐夜 / 墨青夜", () => {
  assert.deepEqual(theme.THEMES.map((t) => t.id), ["classic", "paper", "haze", "coal", "night"]);
  for (const id of ["paper", "haze", "coal", "night"]) assert.equal(typeof theme.THEME_OVERRIDES[id], "object");
});

test("主题覆盖的 key 都得是 T 里真实存在的 token（防拼错）", () => {
  for (const [id, ov] of Object.entries(theme.THEME_OVERRIDES)) {
    for (const k of Object.keys(ov)) assert.ok(k in theme.T, `${id}.${k} 不是 T 的 token（拼错了？）`);
  }
});

test("只有一个强调色：没有 accent2 这种第二套强调（accent2 只映射成 accentHi）", () => {
  assert.ok(!("accent2" in theme.T), "T 里不该有 accent2 —— accent2 只当 accentHi 用（主按钮渐变终点）");
  for (const id of ["paper", "haze", "coal", "night"]) {
    const ov = theme.THEME_OVERRIDES[id];
    assert.ok(ov.accent, `${id} 必须给 accent`);
    assert.ok(!("accent2" in ov), `${id} 不许再带 accent2`);
    assert.ok(ov.accentHi, `${id} 要给 accentHi（= preview 的 accent2）`);
  }
});

test("applyTheme：每套都能切、回经典能复原", () => {
  const base = { ...theme.T };
  for (const id of ["paper", "haze", "coal", "night"]) {
    theme.applyTheme(id);
    assert.equal(theme.currentThemeId(), id);
    assert.equal(theme.T.win, theme.THEME_OVERRIDES[id].win);
    assert.equal(theme.T.accent, theme.THEME_OVERRIDES[id].accent);
    assert.equal(theme.T.appBg, theme.THEME_OVERRIDES[id].appBg);
  }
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

test("每套主题的正文 / 次文 / 弱文 对比度达标（对 panel）", () => {
  for (const id of ["classic", "paper", "haze", "coal", "night"]) {
    theme.applyTheme(id);
    const p = theme.T.panel;
    assert.ok(contrast(theme.T.text1, p) >= 7, `${id} text1 对比度不足`);
    assert.ok(contrast(theme.T.text2, p) >= 4.5, `${id} text2 对比度不足`);
    assert.ok(contrast(theme.T.text3, p) >= 3.5, `${id} text3 对比度不足`);
  }
  theme.applyTheme("classic");
});

test("GRAD_ACCENT 跟着主题走（不是固定橙）", () => {
  for (const id of ["classic", "paper", "haze", "coal", "night"]) {
    theme.applyTheme(id);
    assert.equal(theme.GRAD_ACCENT, `linear-gradient(135deg,${theme.T.accent},${theme.T.accentHi})`);
  }
  theme.applyTheme("classic");
});
