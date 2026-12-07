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
      if (!name) name = cur || "AI";
      blocks.push({ type: "dialog", name, text: p });
      if (name !== "AI") lastChar = name;
      continue;
    }
    // 4) 动作行：整行（圆括号）→ 动作/神态
    if (/^[（(].+[）)]$/.test(p)) {
      blocks.push({ type: "action", name: "", text: p });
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
    let last = "";
    for (const n of names) if (p.includes(n)) last = n;
    if (last) lastChar = last;
  }
  return blocks;
}
