/* 屏 2：故事列表 —— **这屏没有输入条**（发消息只在剧情屏）。 */

async function goStories() {
  showView('stories');
  // 2026-12-15：配对后 SSE 常驻（列表屏也连着）—— 断线提示 / 重连补拉靠它
  connectEvents();
  setHeader({ title: '织梦机 · 手机端', subtitle: '', back: false });
  state.storyId = null;
  state.storyTitle = '';
  state.nodeId = null;
  state.nodeLabel = '';

  const list = $('storyList');
  list.className = 'empty';
  list.textContent = '正在读取…';
  try {
    const d = await api('/m/api/stories');
    setDot('on');
    const items = d.stories || [];
    if (!items.length) {
      list.textContent = '还没有故事。先在电脑上新建一个。';
      return;
    }
    list.className = '';
    list.textContent = '';
    for (const s of items) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'card';
      const t = document.createElement('div');
      t.className = 't';
      t.textContent = s.title;
      const m = document.createElement('div');
      m.className = 'm';
      m.textContent = '最近编辑 ' + (s.updated_at || '—');
      b.append(t, m);
      b.addEventListener('click', () => void goDays(s.id, s.title));
      list.appendChild(b);
    }
  } catch (e) {
    setDot('off');
    list.className = 'err';
    list.textContent = '读取失败：' + e.message;
  }
}
