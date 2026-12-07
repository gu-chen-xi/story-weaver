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
