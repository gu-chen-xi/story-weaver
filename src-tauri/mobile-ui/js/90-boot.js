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
