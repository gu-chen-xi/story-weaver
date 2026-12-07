// 敏感词匹配 / 打码的**共享内核**（2026-12-07 从 sensitive.ts 抽出来）。
//
// 为什么共享：桌面在消息泡里把命中的词打码成 `***`，手机端也得一样 ——
// 但手机页没有构建步骤，只能吃纯 JS。桌面 `sensitive.ts` 在这层上面加
// 输入侧硬拦、流式扣留和渲染缓存；手机只用 `maskSensitive` 和 `cleanBubbleBody`。
//
// 纯函数 + 零依赖 + ESM。词表改这里，`tests/sensitive.test.cjs` 会盯着行为。

/** 命中后用来替换的掩码 */
export const SENSITIVE_MASK = "***";

/** 一条规则：w 是**归一化后**的形态（小写、无分隔符） */
// @typedef {{ w: string, notBefore?: string, notAfter?: string }} SensitiveRule

// 词表按"辱骂 / 脏话"收口，**不要往这里加题材词**（死亡、暴力、政治、宗教都不属于本表）。
// 加词只改数据，不改逻辑；但加了必须补 tests/sensitive.test.cjs 里的用例。
/** @type {ReadonlyArray<{ w: string, notBefore?: string, notAfter?: string }>} */
export const SENSITIVE_RULES = [
  // ===== 辱骂（原有 20 条，误伤的三条改成带护栏） =====
  { w: "傻逼" }, { w: "傻b" }, { w: "傻子吧" },
  { w: "草泥马" }, { w: "去你妈" }, { w: "操你妈" },
  // 「他妈的/你妈的」：紧跟「话/人/事…」时是**字面意思**（"他爸的他妈的话来堵我"），不是脏话
  { w: "你妈的", notBefore: "他爸的", notAfter: "话人事声音脸手眼意见想法态度语气钱病命父母亲家兄姐妹弟儿女" },
  { w: "他妈的", notBefore: "他爸的", notAfter: "话人事声音脸眼意见想法态度语气钱命父母亲家兄姐妹弟儿女" },
  // 前置护栏补「他/你」：让「他妈的/你妈的」只由上面那两条长规则判定（它们有"字面意思"豁免）
  { w: "妈的", notBefore: "妈他你" },     // 放行「妈妈的」「你妈妈的身体」
  // 2026-11-09 补回：上一条重写时把「滚你妈」一起删掉了 —— 它不含「你妈的」，删了就真漏
  { w: "滚你妈" },
  { w: "操你", notBefore: "体" },          // 放行「把体操你们练完」
  { w: "狗东西" }, { w: "混蛋" }, { w: "王八蛋" }, { w: "贱人" }, { w: "婊子" },
  { w: "死全家" }, { w: "杂种", notAfter: "优" }, { w: "废物点心" },   // 放行「杂种优势」
  // ===== 辱骂（2026-11-01 第一批扩充，均为低剧情价值） =====
  { w: "智障" }, { w: "脑残" }, { w: "弱智" }, { w: "白痴" }, { w: "低能儿" },
  { w: "蠢货" }, { w: "蠢猪" }, { w: "蠢驴" }, { w: "蠢蛋" },
  { w: "畜生" }, { w: "畜牲" }, { w: "禽兽" },
  { w: "杂碎", notBefore: "牛羊猪鸡鸭", notAfter: "汤锅" },   // 放行「牛杂碎汤」「羊杂碎」
  { w: "狗屎" }, { w: "狗屁" }, { w: "狗娘养的" }, { w: "狗日的" },   // 不再用裸「狗日」，放行「狗日子」
  { w: "贱货" }, { w: "骚货" }, { w: "下贱" }, { w: "贱骨头" },
  { w: "日你妈" }, { w: "干你娘" }, { w: "妈了个逼" }, { w: "你妈死了" },
  { w: "你全家死" }, { w: "龟儿子" }, { w: "鳖孙" }, { w: "王八羔子" },
  { w: "小杂种" }, { w: "滚犊子" },
  // ===== 脏话 / 粗口（含常见谐音变体） =====
  { w: "傻屄" }, { w: "傻比" }, { w: "沙比" }, { w: "煞笔" }, { w: "傻叉" },
  { w: "逼样" }, { w: "屄" }, { w: "鸡巴" },
  { w: "卧槽" }, { w: "我艹" }, { w: "操蛋" }, { w: "他娘的" },
  { w: "我操", notAfter: "作场演" },       // 放行「自我操作」
  // ===== 字母缩写（走词边界，避免误伤 USB / TMD 型号之类） =====
  { w: "sb" }, { w: "nmsl" }, { w: "tmd" }, { w: "cnm" }, { w: "wcnm" }, { w: "wdnmd" }, { w: "mdzz" },
];

/** 兼容旧引用：只要词面（归一化后的字符串） */
export const SENSITIVE_WORDS = SENSITIVE_RULES.map((r) => r.w);

/** 归一化时会**直接丢掉**的字符：零宽、空白、常见分隔符 */
export const SKIP_CHAR =
  /[\u200B-\u200F\u2060\uFEFF\u00AD\s·・．.。，,、;；:：!！?？"'“”‘’`^*~\-_|/\\()（）\[\]【】<>《》「」『』…—+=#@$%&]/;

/** 按首字符建桶：10k 字的消息也只扫一遍，不跟词表条数相乘 */
const BY_FIRST = new Map();
for (const r of SENSITIVE_RULES) {
  const list = BY_FIRST.get(r.w[0]);
  if (list) list.push(r);
  else BY_FIRST.set(r.w[0], [r]);
}

/** 单字符归一化；常规汉字和 ASCII 走快路（NFKC 对它们是恒等变换），避免逐字调 API */
function foldChar(ch) {
  const c = ch.charCodeAt(0);
  if (c >= 0x4e00 && c <= 0x9fff) return ch;              // 常用汉字
  if (c < 0x80) return c >= 65 && c <= 90 ? String.fromCharCode(c + 32) : ch;
  return ch.normalize("NFKC").toLowerCase();              // 全角 / 兼容字符 / 其它
}

/**
 * 归一化：NFKC（全角→半角）+ 小写 + 丢掉零宽/空白/分隔符。
 * 返回的 map[i] = 归一化后第 i 个字符在**原文**里的下标，
 * 有了它才能把"归一化空间里找到的位置"落回原文去替换。
 *
 * @param {string} src
 * @returns {{ text: string, map: number[] }}
 */
export function normalizeForMatch(src) {
  const chars = [];
  const map = [];
  const s = String(src || "");
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (SKIP_CHAR.test(ch)) continue;
    const n = foldChar(ch);
    // NFKC 可能把 1 个字符拆成多个（如 ㍿）→ 每个都记到同一个原文下标上
    for (let k = 0; k < n.length; k++) {
      chars.push(n[k]);
      map.push(i);
    }
  }
  return { text: chars.join(""), map };
}

const isAsciiWord = (ch) => !!ch && /[a-z0-9]/.test(ch);

function allowed(r, s, i, j) {
  if (r.notBefore && i > 0 && r.notBefore.includes(s[i - 1])) return false;
  if (r.notAfter && j < s.length && r.notAfter.includes(s[j])) return false;
  // 纯字母缩写：前后不能再接字母数字，否则 USB / WCNM2 之类会误伤
  if (/^[a-z]+$/.test(r.w)) {
    if (isAsciiWord(s[i - 1]) || isAsciiWord(s[j])) return false;
  }
  return true;
}

/**
 * 在归一化后的文本里找出所有命中（按起点排序、重叠的只留最长那条）。
 * @param {string} norm
 * @returns {Array<{ start: number, end: number }>}
 */
export function findAllHits(norm) {
  const raw = [];
  for (let i = 0; i < norm.length; i++) {
    const bucket = BY_FIRST.get(norm[i]);
    if (!bucket) continue;
    for (const r of bucket) {
      if (!norm.startsWith(r.w, i)) continue;
      if (allowed(r, norm, i, i + r.w.length)) raw.push({ start: i, end: i + r.w.length });
    }
  }
  raw.sort((a, b) => a.start - b.start || b.end - a.end);
  const out = [];
  let last = -1;
  for (const h of raw) {
    if (h.start < last) continue;
    out.push(h);
    last = h.end;
  }
  return out;
}

/**
 * 把命中的词替换成 `***`（**只用于显示**；库里存的仍然是原文）。
 * 桌面 `sanitizeText` 在这外层加了缓存，手机直接调这个。
 *
 * @param {string} src
 * @returns {string}
 */
export function maskSensitive(src) {
  const s = String(src || "");
  if (!s) return s;
  const { text, map } = normalizeForMatch(s);
  if (!text) return s;
  const hits = findAllHits(text);
  if (!hits.length) return s;
  let out = "";
  let pos = 0;
  for (const h of hits) {
    const start = map[h.start];
    const end = map[h.end - 1] + 1;
    if (start < pos) continue;
    out += s.slice(pos, start) + SENSITIVE_MASK;
    pos = end;
  }
  return out + s.slice(pos);
}
