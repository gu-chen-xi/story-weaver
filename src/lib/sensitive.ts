// 敏感词过滤（纯逻辑 / 零依赖 / 可单测）。
//
// 定位（2026-10-12 用户定，2026-11-01 重申）：**只挡辱骂与脏话**，
// 不做内容审查 —— 剧情里的暴力、死亡、冲突、黑暗题材都是正常创作内容，不在此列。
//
// 三条硬要求（2026-11-01）：
//   ① 输入侧**硬拦**（不允许辱骂 AI 或角色），② 输出侧替换成 ***，
//   ③ 不许误伤正常中文（"妈妈的""狗日子""体操你们"必须放行）。
//
// 为什么不用一个扁平数组做 `includes`：
//   · 原实现区分大小写 → "傻b" 漏、"傻B" 才拦；
//   · 原实现不做归一化 → "傻 逼""傻·逼""ＣＮＭ" 全漏；
//   · 原实现是纯子串 → "妈的" 会把"她回到妈妈的房间"整条拦掉（实测误伤）。
// 所以这里做两件事：**先归一化再匹配**，以及**给容易误伤的短词加前置/后置护栏**。

/** 命中后用来替换的掩码 */
export const SENSITIVE_MASK = "***";

/** 一条规则：w 是**归一化后**的形态（小写、无分隔符） */
export type SensitiveRule = {
  w: string;
  /** 紧挨在词前面的字符命中这些就**不算**（用来躲"妈妈的"里的"妈的"） */
  notBefore?: string;
  /** 紧挨在词后面的字符命中这些就**不算**（用来躲"自我操作"里的"我操"） */
  notAfter?: string;
};

// 词表按"辱骂 / 脏话"收口，**不要往这里加题材词**（死亡、暴力、政治、宗教都不属于本表）。
// 加词只改数据，不改逻辑；但加了必须补 tests/sensitive.test.cjs 里的用例。
export const SENSITIVE_RULES: SensitiveRule[] = [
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
export const SENSITIVE_WORDS: string[] = SENSITIVE_RULES.map((r) => r.w);

/** 归一化时会**直接丢掉**的字符：零宽、空白、常见分隔符 */
const SKIP_CHAR =
  /[\u200B-\u200F\u2060\uFEFF\u00AD\s·・．.。，,、;；:：!！?？"'“”‘’`^*~\-_|/\\()（）\[\]【】<>《》「」『』…—+=#@$%&]/;

/** 按首字符建桶：10k 字的消息也只扫一遍，不跟词表条数相乘 */
const BY_FIRST = new Map<string, SensitiveRule[]>();
for (const r of SENSITIVE_RULES) {
  const list = BY_FIRST.get(r.w[0]);
  if (list) list.push(r);
  else BY_FIRST.set(r.w[0], [r]);
}

/**
 * 归一化：NFKC（全角→半角）+ 小写 + 丢掉零宽/空白/分隔符。
 * 返回的 map[i] = 归一化后第 i 个字符在**原文**里的下标，
 * 有了它才能把"归一化空间里找到的位置"落回原文去替换。
 */
/** 单字符归一化；常规汉字和 ASCII 走快路（NFKC 对它们是恒等变换），避免逐字调 API */
function foldChar(ch: string): string {
  const c = ch.charCodeAt(0);
  if (c >= 0x4e00 && c <= 0x9fff) return ch;              // 常用汉字
  if (c < 0x80) return c >= 65 && c <= 90 ? String.fromCharCode(c + 32) : ch;
  return ch.normalize("NFKC").toLowerCase();              // 全角 / 兼容字符 / 其它
}

export function normalizeForMatch(src: string): { text: string; map: number[] } {
  const chars: string[] = [];
  const map: number[] = [];
  for (let i = 0; i < src.length; i++) {
    const ch = src[i];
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

type Hit = { start: number; end: number };

const isAsciiWord = (ch: string | undefined) => !!ch && /[a-z0-9]/.test(ch);

function allowed(r: SensitiveRule, s: string, i: number, j: number): boolean {
  if (r.notBefore && i > 0 && r.notBefore.includes(s[i - 1])) return false;
  if (r.notAfter && j < s.length && r.notAfter.includes(s[j])) return false;
  // 纯字母缩写：前后不能再接字母数字，否则 USB / WCNM2 之类会误伤
  if (/^[a-z]+$/.test(r.w)) {
    if (isAsciiWord(s[i - 1]) || isAsciiWord(s[j])) return false;
  }
  return true;
}

/** 在归一化后的文本里找出所有命中（按起点排序、重叠的只留最长那条） */
function findAll(norm: string): Hit[] {
  const raw: Hit[] = [];
  for (let i = 0; i < norm.length; i++) {
    const bucket = BY_FIRST.get(norm[i]);
    if (!bucket) continue;
    for (const r of bucket) {
      if (!norm.startsWith(r.w, i)) continue;
      if (allowed(r, norm, i, i + r.w.length)) raw.push({ start: i, end: i + r.w.length });
    }
  }
  raw.sort((a, b) => a.start - b.start || b.end - a.end);
  const out: Hit[] = [];
  let last = -1;
  for (const h of raw) {
    if (h.start < last) continue;
    out.push(h);
    last = h.end;
  }
  return out;
}

export type SensitiveHit = { word: string; start: number; end: number };

/**
 * 查第一条命中（给"输入侧硬拦"用）。
 * 返回的 word 是**原文里的那段字符**，方便提示里原样回显给用户。
 */
export function findSensitive(src: string): SensitiveHit | null {
  const { text, map } = normalizeForMatch(src);
  if (!text) return null;
  const hits = findAll(text);
  if (!hits.length) return null;
  const h = hits[0];
  const start = map[h.start];
  const end = map[h.end - 1] + 1;
  return { word: src.slice(start, end) || text.slice(h.start, h.end), start, end };
}

/** 有没有命中（不需要知道命中了什么时用） */
export function hasSensitive(src: string): boolean {
  const { text } = normalizeForMatch(src);
  return !!text && findAll(text).length > 0;
}

// 渲染层每条消息都会被问一次 → 命中缓存，避免流式期间反复扫同一段长文本
const CACHE = new Map<string, string>();
const CACHE_MAX = 240;

/** 把命中的词替换成 ***（**只用于显示**；库里存的仍然是原文） */
export function sanitizeText(src: string): string {
  if (!src) return src;
  const cached = CACHE.get(src);
  if (cached !== undefined) return cached;
  const out = sanitizeUncached(src);
  if (CACHE.size >= CACHE_MAX) CACHE.clear();
  CACHE.set(src, out);
  return out;
}

function sanitizeUncached(src: string): string {
  const { text, map } = normalizeForMatch(src);
  if (!text) return src;
  const hits = findAll(text);
  if (!hits.length) return src;
  let out = "";
  let pos = 0;
  for (const h of hits) {
    const s = map[h.start];
    const e = map[h.end - 1] + 1;
    if (s < pos) continue;
    out += src.slice(pos, s) + SENSITIVE_MASK;
    pos = e;
  }
  return out + src.slice(pos);
}

/**
 * 所有敏感词的**真前缀**（不含词本身）。
 *
 * 2026-11-29（用户定）：流式过滤从「固定扣住最后 8 个字」改成「**按需扣留**」。
 * 老写法每轮都扣 8 个字 —— 中文流式按字切，等于**半句话**的时间被压着不发，
 * 用户看到的首字延迟里有一大块是它造成的（实测 TTFT ~1s，前 8 字又额外押后）。
 * 新写法只在「缓冲区末尾正好是某个词的开头」时才扣那几个字：
 * 正常文字第一个字立刻下发，检测强度**不降反升**（精确到前缀，不是拍脑袋留 8 个）。
 *
 * 完整词不放进集合 —— 那种情况交给 `findAll` 直接替换。
 */
const TRUE_PREFIX = new Set<string>();
for (const w of SENSITIVE_WORDS) {
  for (let k = 1; k < w.length; k++) TRUE_PREFIX.add(w.slice(0, k));
}

/** 最长真前缀长度；扣留上限，防止将来加超长词时逐字回扫变慢 */
const PREFIX_MAX = Math.max(1, ...SENSITIVE_WORDS.map((w) => w.length - 1));

/**
 * 缓冲区末尾要扣住几个**原文字符**（0 = 可以全部下发）。
 *
 * 判断在**归一化空间**做（"傻 逼" 中间有空格也算"傻"是词首），
 * 但返回的是原文里的字符数 —— 因为要拿来切原串。归一化会丢掉空格/标点，
 * 所以换算时从尾部往回数够 k 个"非跳过字符"，把夹在中间的分隔符一起扣住。
 *
 * @param text 已归一化的缓冲区内容
 * @param buf  原文缓冲区
 */
function holdLenOf(text: string, buf: string): number {
  const max = Math.min(PREFIX_MAX, text.length);
  for (let k = max; k >= 1; k--) {
    if (!TRUE_PREFIX.has(text.slice(-k))) continue;
    let need = k;
    let i = buf.length - 1;
    while (i >= 0 && need > 0) {
      if (!SKIP_CHAR.test(buf[i])) need--;
      i--;
    }
    return buf.length - i - 1;
  }
  return 0;
}

/**
 * 流式增量过滤：**只在末尾可能是敏感词开头时才扣字**。
 *
 * 原来的写法是固定扣住最后 `STREAM_HOLDBACK`（8）个字符 —— 对正常正文纯属白等。
 * 现在：末尾不是任何词的真前缀 → 全部下发；是 → 扣住那 1~4 个字，等后续字符到达再判。
 * 如果某个命中恰好跨过切点，把切点退回到该词起点，整词留到下一轮（那次一定完整）。
 *
 * @param flush 生成结束时传 true，把剩下的尾巴一次性吐出（含掩码）
 */
export function sanitizeStream(
  carry: string,
  delta: string,
  flush = false
): { out: string; carry: string } {
  const buf = carry + delta;
  if (flush) return { out: sanitizeText(buf), carry: "" };
  if (!buf) return { out: "", carry: "" };

  const { text, map } = normalizeForMatch(buf);
  let cut = buf.length - holdLenOf(text, buf);
  if (cut <= 0) return { out: "", carry: buf };

  for (const h of findAll(text)) {
    const s = map[h.start];
    const e = map[h.end - 1] + 1;
    if (s < cut && e > cut) cut = s; // 跨过切点 → 整词留到下一轮
  }
  if (cut <= 0) return { out: "", carry: buf };
  return { out: sanitizeText(buf.slice(0, cut)), carry: buf.slice(cut) };
}
