// 敏感词过滤（桌面侧）。
//
// 定位（2026-10-12 用户定，2026-11-01 重申）：**只挡辱骂与脏话**，
// 不做内容审查 —— 剧情里的暴力、死亡、冲突、黑暗题材都是正常创作内容，不在此列。
//
// 三条硬要求（2026-11-01）：
//   ① 输入侧**硬拦**（不允许辱骂 AI 或角色），② 输出侧替换成 ***，
//   ③ 不许误伤正常中文（"妈妈的""狗日子""体操你们"必须放行）。
//
// 2026-12-07：词表 / 归一化 / 命中扫描 / 打码都搬到 **`sensitiveShared.js`**，
// 桌面和手机端共用同一份（手机端在消息泡里也要打码，见 E-UI-42）。
// 这个文件只剩桌面特有的三件事：输入拦截、流式按需扣留、渲染缓存。

import {
  SENSITIVE_MASK,
  SENSITIVE_RULES as SHARED_RULES,
  SKIP_CHAR,
  findAllHits,
  maskSensitive,
  normalizeForMatch,
} from "./sensitiveShared.js";

export { SENSITIVE_MASK, normalizeForMatch };

/** 一条规则：w 是**归一化后**的形态（小写、无分隔符） */
export type SensitiveRule = {
  w: string;
  /** 紧挨在词前面的字符命中这些就**不算**（用来躲"妈妈的"里的"妈的"） */
  notBefore?: string;
  /** 紧挨在词后面的字符命中这些就**不算**（用来躲"自我操作"里的"我操"） */
  notAfter?: string;
};

export const SENSITIVE_RULES: SensitiveRule[] = SHARED_RULES as SensitiveRule[];

/** 兼容旧引用：只要词面（归一化后的字符串） */
export const SENSITIVE_WORDS: string[] = SENSITIVE_RULES.map((r) => r.w);

export type SensitiveHit = { word: string; start: number; end: number };

/**
 * 查第一条命中（给"输入侧硬拦"用）。
 * 返回的 word 是**原文里的那段字符**，方便提示里原样回显给用户。
 */
export function findSensitive(src: string): SensitiveHit | null {
  const { text, map } = normalizeForMatch(src);
  if (!text) return null;
  const hits = findAllHits(text);
  if (!hits.length) return null;
  const h = hits[0];
  const start = map[h.start];
  const end = map[h.end - 1] + 1;
  return { word: src.slice(start, end) || text.slice(h.start, h.end), start, end };
}

/** 有没有命中（不需要知道命中了什么时用） */
export function hasSensitive(src: string): boolean {
  const { text } = normalizeForMatch(src);
  return !!text && findAllHits(text).length > 0;
}

// 渲染层每条消息都会被问一次 → 命中缓存，避免流式期间反复扫同一段长文本
const CACHE = new Map<string, string>();
const CACHE_MAX = 240;

/** 把命中的词替换成 ***（**只用于显示**；库里存的仍然是原文） */
export function sanitizeText(src: string): string {
  if (!src) return src;
  const cached = CACHE.get(src);
  if (cached !== undefined) return cached;
  const out = maskSensitive(src);
  if (CACHE.size >= CACHE_MAX) CACHE.clear();
  CACHE.set(src, out);
  return out;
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
 * 完整词不放进集合 —— 那种情况交给 `findAllHits` 直接替换。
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

  for (const h of findAllHits(text)) {
    const s = map[h.start];
    const e = map[h.end - 1] + 1;
    if (s < cut && e > cut) cut = s; // 跨过切点 → 整词留到下一轮
  }
  if (cut <= 0) return { out: "", carry: buf };
  return { out: sanitizeText(buf.slice(0, cut)), carry: buf.slice(cut) };
}
