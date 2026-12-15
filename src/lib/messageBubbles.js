// 消息泡：「分行 / 分词」规则的**唯一实现**（2026-12-07 从 parse.ts 抽出来）。
//
// 为什么单独一份：桌面的剧情气泡（`StoryPanel` 调 `parseScriptBlocks`）和手机端
// （`mobile-ui/js/40-chat.js`）**必须是同一套规则**。以前手机那边抄了三个正则，
// 结果手机看 `名字：台词`、`「台词」` 会渲染成旁白/动作（桌面是对话框）。
//
// 两边共用方式：
//   * 桌面：`src/lib/parse.ts` 直接 re-export 这里的函数（TS 用 allowJs 引 .js）；
//   * 手机：`mobile.rs::page_html()` 把**这个文件原样内联**到手机页的模块脚本最前面。
//
// 所以这里必须是**纯函数 + 零依赖 + 纯 ESM**：不引任何模块、不碰 DOM、不用 Node API。
// 改规则 = 改这一处，两边同时生效。

/**
 * 把一条 AI 回复切成「消息泡」里的块。
 *
 * 识别顺序（和旧实现一致，别再改顺序）：强标记台词 → 角色名行 → 冒号台词 →
 * 引号台词（从引号后的描述猜说话人）→ 整行圆括号动作 → 整行 *…* 心声 → 其余旁白。
 *
 * @param {string} content 一条消息的正文
 * @param {string[]} [charNames] 已知角色名（桌面会传角色库；手机没有角色接口，传空数组）
 * @returns {Array<{ type: "dialog" | "action" | "inner" | "narr" | "speaker", name: string, text: string }>}
 */
export function parseScriptBlocks(content, charNames = []) {
  const names = Array.isArray(charNames) ? charNames : [];
  const paras = String(content || "")
    .split(/\n+/)
    .map((s) => s.trim())
    .filter(Boolean);
  const blocks = [];
  let cur = "";
  let lastChar = "";
  // 从引号后的描述推断说话人：医生说/她开口/母亲…
  const resolveAfter = (after) => {
    const m = after.match(/^[，,、\s]*([^，。！？\s]{1,8}?)(?:说|道|开口|低语|喊|吼|又问|又说|接着说|嘟囔|着|道了句)/);
    if (m && m[1]) {
      const n = m[1].replace(/(说|道|问|喊|吼|开口)$/, "");
      if (n === "她" || n === "他") return lastChar || cur || "AI";
      if (n.length >= 1) return n;
    }
    if (/^[，,、\s]*[她他]/.test(after)) return lastChar || cur || "AI";
    const short = after.match(/^[，,、\s]*([^，。！？\s]{1,4})/);
    if (short && short[1]) {
      const hit = names.find((n) => n === short[1]);
      if (hit) return hit;
    }
    return cur || "AI";
  };
  // 描述行（动作/旁白）里出现了哪个已知角色名 → 记成"最近角色"。
  // 引号台词没有「她说」时，靠它推断说话人（2026-12-15：只认 ① 的 [名字] 和 ③ 的
  // 「…」她说 两处不够 —— 「（夏婉琴抬眼打量…）\n“…”」这种最普通的写法会回退成 AI）。
  const bumpLastChar = (s) => {
    let last = "";
    for (const n of names) if (n && s.includes(n)) last = n;
    if (last) lastChar = last;
  };
  for (let i = 0; i < paras.length; i++) {
    const p = paras[i];
    const next = paras[i + 1];
    // 0) 强标记台词：[角色名]“台词”（AI 必须遵守的格式）
    const bm = p.match(/^\s*\[([^\[\]]{1,12})\]\s*(.+)$/);
    if (bm) {
      const nm = bm[1].trim();
      if (nm && !/[。！？!?]/.test(nm)) {
        blocks.push({ type: "dialog", name: nm, text: bm[2].trim() });
        lastChar = nm;
        continue;
      }
    }
    // 1) 角色名行：精确匹配角色库；或短行（≤6字、无句末标点、非括号/引号、不含常见叙述词）且后跟内容
    const isExact = names.some((n) => n && n === p);
    const isLikely =
      p.length <= 6 &&
      !/[。！？!?：:]$/.test(p) &&
      !/^[（(]/.test(p) &&
      !/^[「“"]/.test(p) &&
      !/(的|了|在|很|着|过|说|道|想|像|是|有|她|他|个|块|点|声|次|天|年)/.test(p) &&
      !!next;
    if (isExact || isLikely) {
      cur = p;
      blocks.push({ type: "speaker", name: "", text: p });
      continue;
    }
    // 2) 台词行：以“名字：/名字说：”开头 → 人物对话
    const m = p.match(/^([^：:]{1,14})[：:]\s*(.+)$/);
    if (m) {
      const rawName = m[1].trim();
      const name = rawName.replace(/(说|道|问|喊|吼)$/, "");
      blocks.push({ type: "dialog", name, text: m[2].trim() });
      if (name !== "AI") lastChar = name;
      continue;
    }
    // 3) 台词行：以引号开头 → 从引号后描述推断说话人
    const qm = p.match(/^[「“"]([\s\S]*?)[」”"]/);
    if (qm) {
      const after = p.slice(qm[0].length);
      let name = "";
      if (after.trim()) name = resolveAfter(after);
      // 引号后面没有「她说」时：先用最近一条"说话人行"，再退到最近提到的角色（描述行里的名字）
      if (!name) name = cur || lastChar || "AI";
      blocks.push({ type: "dialog", name, text: p });
      if (name !== "AI") lastChar = name;
      continue;
    }
    // 4) 动作行：整行（圆括号）→ 动作/神态
    if (/^[（(].+[）)]$/.test(p)) {
      blocks.push({ type: "action", name: "", text: p });
      // 动作里点到的角色 → 记成"最近角色"，后面没有出处的引号台词据此归属
      bumpLastChar(p);
      continue;
    }
    // 4.5) 沉浸式心声：整行 *……* → 角色内心原声（渲染为心声样式，不显示星号）
    const im = p.match(/^\*+\s*([\s\S]+?)\s*\*+$/);
    if (im && im[1].trim()) {
      blocks.push({ type: "inner", name: "", text: im[1].trim() });
      continue;
    }
    // 5) 其余：旁白，更新最近角色
    blocks.push({ type: "narr", name: "", text: p });
    bumpLastChar(p);
  }
  return blocks;
}

// ===== 导演指令前缀（2026-12-07 从 constants.ts / parse.ts 搬来，两边共用）=====
// 格式：〔导演指令〕<指令内容>（可多行）\n\n<用户正文>；后端按同一前缀剥离，
// 改这里要同步改 `src-tauri/src/relations.rs` 的 DIRECTOR_TAG。

/** 导演指令前缀（用户消息开头那一段） */
export const DIRECTOR_TAG = "〔导演指令〕";

/** 行首匹配（容忍前导空白） */
export const DIRECTOR_TAG_RE = /^\s*〔导演指令〕/;

/** 取出这一轮的导演指令内容（没有则空串） */
export function parseDirector(text) {
  const t = String(text || "").replace(/^\s+/, "");
  if (!DIRECTOR_TAG_RE.test(t)) return "";
  return t.replace(DIRECTOR_TAG_RE, "").split(/\n{2,}/)[0].trim();
}

/** 去掉导演指令段，只留用户正文（气泡正文 / 剧本渲染用） */
export function stripDirector(text) {
  const raw = String(text || "");
  const t = raw.replace(/^\s+/, "");
  if (!DIRECTOR_TAG_RE.test(t)) return raw;
  const rest = t.replace(DIRECTOR_TAG_RE, "").split(/\n{2,}/);
  return rest.length > 1 ? rest.slice(1).join("\n\n").trim() : "";
}

// ===== 气泡里不该出现的"协议行"（2026-12-07 从 parse.ts / failure.ts 搬来，两边共用）=====

/** 流式失败标记：后端在已生成正文末尾追加 `〔失败原因〕xxx`，正文要剥掉、界面单独显示 */
export const FAIL_MARK = "〔失败原因〕";

/** 正文部分（去掉失败原因段） */
export function stripFailure(content) {
  const s = String(content || "");
  const i = s.indexOf(FAIL_MARK);
  return i < 0 ? s : s.slice(0, i);
}

/** 失败原因（没有则 null） */
export function failureOf(content) {
  const s = String(content || "");
  const i = s.indexOf(FAIL_MARK);
  if (i < 0) return null;
  return s.slice(i + FAIL_MARK.length).trim() || "未知原因";
}

/** 导演代价协议标记；改这里要同步改 `src-tauri/src/director.rs` 的 COST_TAG */
export const COST_TAG = "〔导演代价〕";

/**
 * 末尾「协议区」的起始行号：从最后一行往上跳过空行、导演代价行、态度标记行，
 * 遇到正文就停。与后端 `memory::protocol_block_start` 同一口径。
 *
 * 为什么要"协议区"而不是"最后一行"：同一轮里两条协议都要写（态度 + 代价），
 * 谁在前谁在后都可能 —— 2026-10-27 实测里收据被态度标记挤到倒数第二行，只认最后一行就会漏账。
 */
function protocolBlockStart(lines) {
  let start = lines.length;
  for (let i = lines.length - 1; i >= 0; i--) {
    const t = lines[i].trim();
    if (t === "" || t.startsWith(COST_TAG) || isStanceMarkerLine(t)) {
      start = i;
      continue;
    }
    break;
  }
  return start;
}

/**
 * 剥掉回复**末尾协议区**的导演代价行（只认末尾协议区，和后端 strip_receipt 同规则）。
 *
 * 为什么不 filter 全部行：正文中间出现同名字样是剧情文本（"她在账本上写〔导演代价〕…"），
 * 删掉就是改用户的剧情。只有末尾那一行属于协议。
 */
export function stripCostMarker(content) {
  const text = String(content || "");
  const lines = text.split("\n");
  const start = protocolBlockStart(lines);
  if (start >= lines.length) return text;
  const kept = lines.filter((l, i) => !(i >= start && l.trim().startsWith(COST_TAG)));
  const rest = kept.join("\n").trim();
  // 剥完变空（模型只写了协议行）→ 退回原文：宁可多一行，也不要存一条空气泡
  return rest || text;
}

/**
 * 这一整行是不是表态标记 —— **只判形状，不判值**（容忍全角/半角冒号与首尾标点）。
 *
 * 2026-10-27 实测：模型自创过「〔态度 冷淡〕」这种表外值。解析可以不认（退回台词打分），
 * 但**展示必须剥掉** —— 否则气泡里会冒出一个小方块，用户不知道那是什么。
 */
export function isStanceMarkerLine(line) {
  const t = String(line || "").trim().replace(/^[。.,，！!\s]+|[。.,，！!\s]+$/g, "");
  return t.length <= 24 && t.startsWith("〔态度") && t.endsWith("〕");
}

/** 剥掉 AI 回复里的「表态标记」行（`〔态度:接受〕` / `〔态度:拒绝〕`） */
export function stripStanceMarker(content) {
  return String(content || "")
    .split("\n")
    .filter((line) => !isStanceMarkerLine(line))
    .join("\n")
    .trim();
}

/**
 * 一条消息正文在气泡里该长什么样：剥失败段 → 剥导演代价 → 剥态度标记 → （可选）打码。
 *
 * 这就是桌面 `StoryPanel` 的 `cleanBody`，**手机端也调它** —— 以前手机直接显示原文，
 * 会把 `〔态度:接受〕` 这类协议行漏在气泡里（E-UI-42）。
 *
 * @param {string} content
 * @param {(s: string) => string} [mask] 打码函数（桌面传 `sanitizeText`；不传 = 不打码）
 * @returns {string}
 */
export function cleanBubbleBody(content, mask) {
  const stripped = stripCostMarker(stripStanceMarker(stripFailure(content)));
  return typeof mask === "function" ? mask(stripped) : stripped;
}
