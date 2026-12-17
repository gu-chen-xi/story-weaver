/* 启动：绑「返回」和「断开这台手机」，然后按有没有配对过决定进哪一屏。 */

el.back.addEventListener('click', () => {
  if (state.view === 'chat') void goDays(state.storyId, state.storyTitle);
  else if (state.view === 'days') void goStories();
});

$('unpair').addEventListener('click', () => {
  state.token = '';
  localStorage.removeItem(TOKEN_KEY);
  showPair('已在这台手机上断开。电脑那边也要点「踢掉」或「重新生成」才算失效。');
});

if (state.token) void goStories();
else showPair('');

// 2026-12-15（实机反馈 · 问题五）：手机切到后台（锁屏 / 回桌面）再回来，页面既不重拉也不重连。
// 回到前台时：SSE 断了就重连；按当前屏补拉一次数据。
function onResume() {
  if (document.hidden || !state.token || state.view === 'pair') return;
  if (es && es.readyState === 2) {
    // 2 = EventSource.CLOSED
    es.close();
    es = null;
  }
  if (!es) connectEvents();
  if (state.view === 'chat') void reloadMessages();
  else if (state.view === 'days') void goDays(state.storyId, state.storyTitle);
  else if (state.view === 'stories') void goStories();
}
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) onResume();
});
window.addEventListener('pageshow', () => onResume());

// 2026-12-15 实机反馈：点输入框时页面会自动放大，收起键盘后还停在放大状态。
// 根因是 iOS 对「字号 < 16px 的输入框」聚焦时强制放大（app.css 已把 #input 抬到 16px）；
// 这里再挡一下双指缩放 —— Safari 从 iOS 10 起会忽略 viewport 的 user-scalable=no。
document.addEventListener('gesturestart', (e) => e.preventDefault());
document.addEventListener('gesturechange', (e) => e.preventDefault());
document.addEventListener(
  'touchmove',
  (e) => {
    if (e.touches && e.touches.length > 1) e.preventDefault();
  },
  { passive: false }
);

/* ---------- 外观主题（2026-12-17）：手机跟桌面选的同一套 ----------
 * 桌面 main.tsx 启动时把主题写进 configs 的 ui.theme；手机从 /m/api/health 的 theme 字段读。
 * 口子：① 想换整套手机配色 → 只改下面的 PHONE_THEMES 一张表；
 *      ② 想加图片背景 → 把 document.documentElement 的 --app-bg 设成 url(...)（app.css 的 body 读 var(--app-bg, var(--win))）。 */
const PHONE_THEMES = {
  paper: { win: "#f1e9dc", panel: "#fffdf8", line: "#dbceb9", fill: "#faf5ec", text1: "#33291d", text2: "#5d4e3c", text3: "#6b5842", accent: "#755231", "on-accent": "#fffaf0", ok: "#4a6d4a", danger: "#a8453a", info: "#4d6f9e" },
  haze: { win: "#edf1f6", panel: "#fcfdfe", line: "#d0d9e3", fill: "#f7f9fb", text1: "#1f2a36", text2: "#4a5868", text3: "#556477", accent: "#3c5d84", "on-accent": "#f7fafc", ok: "#3a6e54", danger: "#a6423c", info: "#3a6aa8" },
  coal: { win: "#15100c", panel: "#231b15", line: "#403125", fill: "#211913", text1: "#f3e8da", text2: "#c9b6a3", text3: "#a28e7a", accent: "#d3874f", "on-accent": "#1d0f05", ok: "#63b27a", danger: "#e0705f", info: "#86a8d6" },
  night: { win: "#0c1722", panel: "#182733", line: "#30495f", fill: "#121f2c", text1: "#e8f0f7", text2: "#aebfce", text3: "#90a5b7", accent: "#85b7c2", "on-accent": "#07181d", ok: "#66bc8f", danger: "#e87a72", info: "#84aee0" },
};
(async function phoneTheme() {
  try {
    const r = await fetch('/m/api/health');
    const h = await r.json();
    const t = PHONE_THEMES[h.theme];
    if (!t) return; // classic 或不认识 → 用 app.css 里的经典值
    const s = document.documentElement.style;
    for (const k of Object.keys(t)) s.setProperty('--' + k, t[k]);
  } catch (e) { /* 拿不到就用经典色 */ }
})();
