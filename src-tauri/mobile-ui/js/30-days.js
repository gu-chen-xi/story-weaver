/* 屏 3：某个故事的天列表 —— **这屏没有输入条**。
 *
 * 节点是全树的（含分支）：**按分支分组**（2026-12-18 改；以前只给分支节点打一个「分支」标，没分组）。
 * 顺序：主线一组，然后每条分支一组（分支名 + 分支色点 + 天数）。点某一天进剧情屏；
 * 那一天发消息时，电脑会自动切到这一天（设计 §8.2）。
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

    // 分组：主线（branch_id 为空）+ 每条分支
    const groups = [{ id: null, name: '主线', color: '', nodes: [] }];
    for (const b of d.branches || []) {
      groups.push({ id: b.id, name: b.name || '分支', color: b.color || '', nodes: [] });
    }
    const byId = new Map(groups.map((g) => [g.id, g]));
    for (const n of nodes) {
      let g = byId.get(n.branch_id || null);
      if (!g) {
        // 兜底：节点挂着的分支不在 branches 里（分支被删了？）→ 单独一组，不丢节点
        g = { id: n.branch_id, name: '分支', color: '', nodes: [] };
        groups.push(g);
        byId.set(g.id, g);
      }
      g.nodes.push(n);
    }

    for (const g of groups) {
      if (!g.nodes.length) continue;
      const head = document.createElement('div');
      head.className = 'bgrp';
      const dot = document.createElement('span');
      dot.className = 'bgrpdot';
      if (g.color) dot.style.background = g.color;
      const nm = document.createElement('span');
      nm.className = 'bgrpname';
      nm.textContent = g.name;
      const cnt = document.createElement('span');
      cnt.className = 'bgrpcnt';
      cnt.textContent = g.nodes.length + ' 天';
      head.append(dot, nm, cnt);
      list.appendChild(head);

      for (const n of g.nodes) {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'card';

        const t = document.createElement('div');
        t.className = 't';
        t.textContent = n.date_label + (n.is_flashback ? ' · 回忆' : '');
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
    }
  } catch (e) {
    setDot('off');
    list.className = 'err';
    list.textContent = '读取失败：' + e.message;
  }
}
