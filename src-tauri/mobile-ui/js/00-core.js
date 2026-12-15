/* 手机端公共层：元素引用、token、路由（哪一屏）、顶栏、横幅、API 封装。
 *
 * 边界：这一层**不含业务逻辑** —— 手机只负责"把话递过去 + 把电脑推来的事件画出来"。
 * 生成、写库、关系分析全在电脑上（见 docs/design/手机端生成与状态同步.md）。
 */

const TOKEN_KEY = 'sw_mobile_token';
const $ = (id) => document.getElementById(id);

const el = {
  back: $('back'),
  title: $('title'),
  subtitle: $('subtitle'),
  dot: $('dot'),
  banner: $('banner'),
};

const state = {
  token: localStorage.getItem(TOKEN_KEY) || '',
  view: 'pair',
  storyId: null,
  storyTitle: '',
  nodeId: null,
  nodeLabel: '',
  // 当前故事的角色名（给消息泡推断「“台词”」的说话人用，和桌面 parseScriptBlocks 的 charNames 同一份）
  charNames: [],
  // 刚发出去的那句：被拒 / 失败时回填输入框（2026-12-15）
  pendingText: '',
};

/** 顶栏：标题 / 副标题 / 返回键 */
function setHeader(parts) {
  const p = parts || {};
  if (p.title !== undefined) el.title.textContent = p.title;
  if (p.subtitle !== undefined) el.subtitle.textContent = p.subtitle;
  el.back.hidden = !p.back;
}

/** 横幅：断线 / 被拒 / 出错都走这里（空串 = 收起） */
function setBanner(text) {
  el.banner.hidden = !text;
  el.banner.textContent = text || '';
}

function setDot(kind) {
  el.dot.className = 'dot' + (kind ? ' ' + kind : '');
}

const SCREENS = ['scr-pair', 'scr-stories', 'scr-days', 'scr-chat'];
function showView(name) {
  state.view = name;
  for (const id of SCREENS) $(id).classList.toggle('active', id === 'scr-' + name);
  // 2026-12-15：SSE 配对后就**常驻**（不再离开剧情屏就断）——
  // 否则在列表屏/天列表屏时断了网，没有连接可报错 → 用户看不到「已断开」（问题六）。
  window.scrollTo(0, 0);
}

/** 带 token 的请求。401 → 回配对屏（电脑那边踢了 / 重新生成过码）。 */
async function api(path, options) {
  const opts = Object.assign({}, options || {});
  opts.headers = Object.assign({}, opts.headers || {}, { 'X-Token': state.token });
  const r = await fetch(path, opts);
  if (r.status === 401) {
    state.token = '';
    localStorage.removeItem(TOKEN_KEY);
    showPair('需要重新配对（电脑那边可能点了「踢掉」或重新生成了码）');
    throw new Error('未配对');
  }
  let j = null;
  try {
    j = await r.json();
  } catch (_) {
    throw new Error('电脑返回的内容看不懂（HTTP ' + r.status + '）');
  }
  if (!j.ok) throw new Error(j.error || '请求失败（HTTP ' + r.status + '）');
  return j;
}

function showPair(msg) {
  closeEvents(); // 回配对屏（401 / 主动断开）→ 把 SSE 关掉
  showView('pair');
  setHeader({ title: '织梦机 · 手机端', subtitle: '', back: false });
  setDot('');
  setBanner('');
  if (msg) $('pairMsg').textContent = msg;
}
