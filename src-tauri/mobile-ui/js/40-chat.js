/* 屏 4：剧情 —— 读消息、渲染流、发话、停止。**唯一带输入条**的屏。
 *
 * 生成在**电脑**上跑：这里 POST 一句话拿到 requestId，然后靠 SSE 把 delta/done/error 画出来。
 * 手机不上传任何内容、也不写库。
 */

let es = null;
let streamingBubble = null;
let currentRequestId = null;

/* ---------- 渲染 ---------- */

function scrollChatToBottom() {
  const m = $('msgList');
  m.scrollTop = m.scrollHeight;
}

/** assistant 正文按「消息泡」规则分块 —— 规则来自 `messageBubbles.js`（**桌面共用同一份**）。
 *
 * 进来先过 `cleanBubbleBody`：剥掉〔失败原因〕/〔导演代价〕/〔态度:…〕这些协议行，
 * 再把敏感词打码成 *** —— 和桌面 StoryPanel 的 `cleanBody` 是同一套（E-UI-42）。
 * 这里只负责把块画出来：类型 → class（和桌面配色/字号一一对应），文本一律 textContent。
 */
function renderAssistantBody(container, text) {
  const body = cleanBubbleBody(String(text || ''), maskSensitive);
  for (const b of parseScriptBlocks(body, [])) {
    const div = document.createElement('div');
    if (b.type === 'speaker') {
      div.className = 'line-speaker';
      div.textContent = b.text;
    } else if (b.type === 'narr') {
      div.className = 'line-narr';
      div.textContent = b.text;
    } else if (b.type === 'action') {
      div.className = 'line-act';
      div.textContent = b.text;
    } else if (b.type === 'inner') {
      div.className = 'line-inner';
      div.textContent = b.text;
    } else {
      div.className = 'line-dialog';
      if (b.name) {
        const sp = document.createElement('span');
        sp.className = 'name';
        sp.textContent = b.name;
        div.appendChild(sp);
      }
      div.appendChild(document.createTextNode(b.text));
    }
    container.appendChild(div);
  }
}

function appendBubble(role, fill) {
  const wrap = document.createElement('div');
  wrap.className = 'msg ' + role;
  const bubble = document.createElement('div');
  bubble.className = 'bubble';
  if (fill) fill(bubble);
  wrap.appendChild(bubble);
  $('msgList').appendChild(wrap);
  return bubble;
}

/** 把一批消息画出来（进屏 / 生成结束后重拉都走这里）。 */
function renderMessages(msgs) {
  const list = $('msgList');
  list.textContent = '';
  streamingBubble = null;
  if (!msgs.length) {
    const p = document.createElement('div');
    p.className = 'empty';
    p.textContent = '这一天还没有对话。';
    list.appendChild(p);
    return;
  }
  let lastTod = '';
  for (const m of msgs) {
    if (m.tod && m.tod !== lastTod) {
      lastTod = m.tod;
      const t = document.createElement('div');
      t.className = 'tod';
      t.textContent = m.tod;
      list.appendChild(t);
    }
    const isUser = m.role === 'user';
    appendBubble(isUser ? 'user' : 'assistant', (bubble) => {
      // 用户气泡也过一遍（剥协议行 + 打码 + 去掉〔导演指令〕前缀）——
      // 和桌面 StoryPanel 的 `stripDirector(cleanBody(...))` 完全同一套
      if (isUser) bubble.textContent = stripDirector(cleanBubbleBody(m.content, maskSensitive));
      else renderAssistantBody(bubble, m.content);
      // 失败原因被 cleanBubbleBody 剥掉了，单独用红字补在气泡底部（和桌面一致）
      if (!isUser) {
        const why = failureOf(m.content);
        if (why) {
          const f = document.createElement('div');
          f.className = 'fail';
          f.textContent = '⚠ 失败原因：' + why;
          bubble.appendChild(f);
        }
      }
    });
  }
  scrollChatToBottom();
}

async function reloadMessages() {
  if (!state.storyId || !state.nodeId) return;
  try {
    const d = await api(
      '/m/api/story/' + encodeURIComponent(state.storyId) + '/node/' + state.nodeId + '/messages'
    );
    renderMessages(d.messages || []);
  } catch (e) {
    setBanner('读取消息失败：' + e.message);
  }
}

/* ---------- 进屏 ---------- */

async function goChat(storyId, storyTitle, nodeId, nodeLabel) {
  showView('chat');
  setHeader({ title: nodeLabel || '剧情', subtitle: storyTitle || '', back: true });
  state.storyId = storyId;
  state.storyTitle = storyTitle || '';
  state.nodeId = nodeId;
  state.nodeLabel = nodeLabel || '';

  const list = $('msgList');
  list.textContent = '';
  const p = document.createElement('div');
  p.className = 'empty';
  p.textContent = '正在读取…';
  list.appendChild(p);

  setBusy(false);
  await reloadMessages();
  connectEvents();
}

/* ---------- 生成（SSE） ---------- */

function setBusy(on, who) {
  $('sendBtn').hidden = !!on;
  $('stopBtn').hidden = !on;
  if (on) setBanner((who || '电脑') + '正在生成…');
  else setBanner('');
}

function connectEvents() {
  if (es || !state.token) return;
  es = new EventSource('/m/api/events?token=' + encodeURIComponent(state.token));

  es.addEventListener('hello', (e) => {
    setDot('on');
    try {
      const d = JSON.parse(e.data);
      if (d.state === 'running') setBusy(true, d.origin === 'phone' ? '手机' : '电脑');
    } catch (_) { /* 丢一条事件不值得打扰用户 */ }
  });

  es.addEventListener('start', (e) => {
    try {
      const d = JSON.parse(e.data);
      setBusy(true, d.origin === 'phone' ? '手机' : '电脑');
    } catch (_) { /* 同上 */ }
    streamingBubble = null;
  });

  es.addEventListener('delta', (e) => {
    let d = null;
    try { d = JSON.parse(e.data); } catch (_) { return; }
    if (!streamingBubble) {
      streamingBubble = appendBubble('assistant', (bubble) => {
        bubble.textContent = '';
      });
    }
    streamingBubble.textContent += d.text;
    scrollChatToBottom();
  });

  es.addEventListener('done', async () => {
    setBusy(false);
    streamingBubble = null;
    currentRequestId = null;
    await reloadMessages();
  });

  es.addEventListener('cancel', async () => {
    setBusy(false);
    streamingBubble = null;
    currentRequestId = null;
    setBanner('已停止');
    await reloadMessages();
  });

  es.addEventListener('error', (e) => {
    // EventSource 的网络错误也会走 error；带 data 的才是服务端推的"生成出错/被拒"
    if (e && e.data) {
      let why = '';
      try { why = JSON.parse(e.data).message || ''; } catch (_) { /* 用兜底文案 */ }
      setBusy(false);
      streamingBubble = null;
      currentRequestId = null;
      setBanner(why || '生成出错');
      // 被拒时把刚才乐观渲染的那条撤掉（电脑根本没写库），别留个幽灵消息
      void reloadMessages();
      return;
    }
    setDot('off');
    setBanner('已断开 · 确认电脑上的软件还在运行');
  });
}

function closeEvents() {
  if (es) {
    es.close();
    es = null;
  }
  streamingBubble = null;
  currentRequestId = null;
  setBusy(false);
}

/* ---------- 发话 / 停止 ---------- */

async function sendMessage() {
  const text = ($('input').value || '').trim();
  if (!text || !state.storyId || !state.nodeId) return;
  if ($('sendBtn').hidden) return; // 正在生成中

  $('input').value = '';
  setBusy(true, '电脑');
  appendBubble('user', (bubble) => {
    bubble.textContent = stripDirector(cleanBubbleBody(text, maskSensitive));
  });
  scrollChatToBottom();

  try {
    const j = await api(
      '/m/api/story/' + encodeURIComponent(state.storyId) + '/node/' + state.nodeId + '/send',
      {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ text }),
      }
    );
    currentRequestId = j.requestId;
  } catch (e) {
    setBusy(false);
    setBanner('发送失败：' + e.message);
    await reloadMessages();
  }
}

async function stopGeneration() {
  if (!currentRequestId) return;
  try {
    await api('/m/api/cancel', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ requestId: currentRequestId }),
    });
  } catch (e) {
    setBanner('停止失败：' + e.message);
  }
}

$('composer').addEventListener('submit', (e) => {
  e.preventDefault();
  void sendMessage();
});
$('stopBtn').addEventListener('click', () => void stopGeneration());

// 手机键盘的"发送"键 + 回车发送（不换行）；Shift+Enter 才是换行
$('input').addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    void sendMessage();
  }
});
