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
  for (const b of parseScriptBlocks(body, state.charNames)) {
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

  // 角色名：引号台词没有 [名字] 前缀时，要靠它推断说话人（和桌面一样，传 charNames）。
  // 拿不到只影响推断，不影响看消息。
  try {
    const c = await api('/m/api/story/' + encodeURIComponent(storyId) + '/characters');
    state.charNames = (c.characters || []).map((x) => x.name).filter(Boolean);
  } catch (e) {
    state.charNames = [];
  }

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

/** 正在生成的那一份属于哪儿（2026-12-15：手机只画自己正在看的那天；电脑在别的天发时不能画到这里来）。
 *  没有 storyId/nodeId（旧后端）时按"当前"处理。 */
let streamTarget = null;

function isMyStream(d) {
  if (!d || d.nodeId == null) return true;
  return String(d.storyId) === String(state.storyId) && Number(d.nodeId) === Number(state.nodeId);
}

/** 「谁在生成」的统一入口（hello / start 共用）。
 *  2026-12-15：不再"手机赢" —— 谁在生成都一样：另一边只看得到「停止」，想发先停。 */
function enterBusy(d) {
  setBusy(true, d.origin === 'phone' ? '手机' : '电脑');
  if (d.requestId) currentRequestId = d.requestId; // 停止按钮对任何来源的生成都能用
  streamTarget = { storyId: d.storyId, nodeId: d.nodeId };
  if (state.view === 'chat' && !isMyStream(d)) setBanner('电脑正在另一个对话里生成…（这里看不到）');
}

function connectEvents() {
  if (es || !state.token) return;
  es = new EventSource('/m/api/events?token=' + encodeURIComponent(state.token));

  es.addEventListener('hello', (e) => {
    setDot('on');
    try {
      const d = JSON.parse(e.data);
      if (d.state === 'running') enterBusy(d);
      // 2026-12-15：重连 / 回前台后的补拉 —— 手机切后台期间电脑发了消息，回来要能看到
      if (state.view === 'chat') void reloadMessages();
    } catch (_) { /* 丢一条事件不值得打扰用户 */ }
  });

  es.addEventListener('start', (e) => {
    let d = {};
    try { d = JSON.parse(e.data); } catch (_) { /* 同上 */ }
    enterBusy(d);
    streamingBubble = null;
  });

  es.addEventListener('delta', (e) => {
    let d = null;
    try { d = JSON.parse(e.data); } catch (_) { return; }
    // 2026-12-15（问题四）：电脑在别的那天/别的故事生成 —— 不画到当前屏上
    if (state.view !== 'chat' || !isMyStream(streamTarget)) return;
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
    streamTarget = null;
    state.pendingText = '';
    if (state.view === 'chat') await reloadMessages();
  });

  es.addEventListener('cancel', async () => {
    setBusy(false);
    streamingBubble = null;
    currentRequestId = null;
    streamTarget = null;
    state.pendingText = '';
    setBanner('已停止');
    if (state.view === 'chat') await reloadMessages();
  });

  es.addEventListener('error', (e) => {
    // EventSource 的网络错误也会走 error；带 data 的才是服务端推的"生成出错/被拒"
    if (e && e.data) {
      let why = '';
      try { why = JSON.parse(e.data).message || ''; } catch (_) { /* 用兜底文案 */ }
      setBusy(false);
      streamingBubble = null;
      currentRequestId = null;
      streamTarget = null;
      setBanner(why || '生成出错');
      // 2026-12-15：被拒 / 出错 → 把刚发的那句还给输入框（别让用户重打）
      if (state.pendingText && !$('input').value) $('input').value = state.pendingText;
      state.pendingText = '';
      // 被拒时把刚才乐观渲染的那条撤掉（电脑根本没写库），别留个幽灵消息
      if (state.view === 'chat') void reloadMessages();
      return;
    }
    setDot('off');
    setBanner('已断开 · 确认电脑上的软件还在运行');
  });

  // 2026-12-16（E-UI-49）：桌面删 / 改了消息 → 手机重拉自己正在看的那天
  // 2026-12-17：一组对话删除会按条广播多次 → 去抖（120ms）合并，只 reload 一次
  let changedTimer = null;
  es.addEventListener('changed', (e) => {
    try {
      const d = JSON.parse(e.data);
      if (state.view !== 'chat') return;
      if (String(d.storyId) !== String(state.storyId) || Number(d.nodeId) !== Number(state.nodeId)) return;
      if ($('sendBtn').hidden) return; // 正在生成中：别把流式气泡刷掉（done 之后本来就会重拉）
      if (changedTimer) clearTimeout(changedTimer);
      changedTimer = setTimeout(() => { changedTimer = null; void reloadMessages(); }, 120);
    } catch (_) { /* 丢一条事件不值得打扰用户 */ }
  });
}

function closeEvents() {
  if (es) {
    es.close();
    es = null;
  }
  streamingBubble = null;
  currentRequestId = null;
  streamTarget = null;
  setBusy(false);
}

/* ---------- 发话 / 停止 ---------- */

async function sendMessage() {
  const text = ($('input').value || '').trim();
  if (!text || !state.storyId || !state.nodeId) return;
  if ($('sendBtn').hidden) return; // 正在生成中

  $('input').value = '';
  state.pendingText = text; // 被拒 / 发送失败时回填输入框用（2026-12-15）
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
    // 2026-12-15：被拒（敏感词 / 别处在生成 / 电脑拒收）→ 把这句话还回输入框，能改再发
    if (!$('input').value) $('input').value = text;
    state.pendingText = '';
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
