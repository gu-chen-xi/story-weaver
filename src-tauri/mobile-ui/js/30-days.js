/* 屏 3：某个故事的天列表 —— **这屏没有输入条**。
 *
 * 节点是全树的（含分支）：主线节点标天数，分支节点额外标一个「分支」。
 * 点某一天进剧情屏；那一天发消息时，电脑会自动切到这一天（设计 §8.2）。
 */

async function goDays(storyId, storyTitle) {
  showView('days');
  setHeader({ title: storyTitle || '剧情', subtitle: '选择一天', back: true });
  state.storyId = storyId;
  state.storyTitle = storyTitle || '';
  state.nodeId = null;
  state.nodeLabel = '';

  const list = $('dayList');
  list.className = 'empty';
  list.textContent = '正在读取…';
  try {
    const d = await api('/m/api/story/' + encodeURIComponent(storyId) + '/nodes');
    setDot('on');
    const nodes = (d.nodes || []).slice().sort((a, b) => a.sort_order - b.sort_order);
    if (!nodes.length) {
      list.textContent = '这个故事还没有剧情节点。先在电脑上开个头。';
      return;
    }
    list.className = '';
    list.textContent = '';
    for (const n of nodes) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'card';

      const t = document.createElement('div');
      t.className = 't';
      t.textContent = n.date_label + (n.is_flashback ? ' · 回忆' : '');
      if (n.branch_id) {
        const tag = document.createElement('span');
        tag.className = 'tag';
        tag.textContent = '分支';
        t.appendChild(tag);
      }
      b.appendChild(t);

      if (n.day_summary) {
        const m = document.createElement('div');
        m.className = 'm';
        m.textContent = n.day_summary;
        b.appendChild(m);
      }
      b.addEventListener('click', () => void goChat(storyId, storyTitle, n.id, n.date_label));
      list.appendChild(b);
    }
  } catch (e) {
    setDot('off');
    list.className = 'err';
    list.textContent = '读取失败：' + e.message;
  }
}
