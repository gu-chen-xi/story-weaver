// 前端纯逻辑单元测试 —— `lib/parse.ts` 的解析 / 格式化 / 预算计算。
//
// 运行：`npm test`
//
// 为什么是 .cjs 纯 JS 而不是 .ts：
//   ① 本机 npm 网络不通，装不了 vitest / @types/node；
//   ② tsc 只负责把 `src/lib` 编译成 `.tmp/fe-tests/src/...`，
//      测试本身用 Node 自带的 `node:test` + `node:assert`，**不需要任何类型包**。
//
// 为什么值得测这些：`parseScriptBlocks` 决定剧情气泡怎么分块渲染，
// `computeBudget` 决定「生成参数」页显示的 token 分布 —— 都是纯函数，
// 一旦改坏，界面上表现得很隐蔽（分块错了 / 数字不对），靠眼睛很难发现。

const test = require("node:test");
const assert = require("node:assert/strict");

const {
  computeBudget,
  estimateTokens,
  eventLabel,
  fmtNum,
  normRelState,
  parseDebugHistory,
  parseDirector,
  parseScriptBlocks,
  sectionColor,
  splitPromptSections,
  stripDirector,
  stripStanceMarker,
  isStanceMarkerLine,
} = require("../.tmp/fe-tests/src/lib/parse.js");

// ─────────────────────────── estimateTokens ───────────────────────────

test("estimateTokens：空文本为 0", () => {
  assert.equal(estimateTokens(""), 0);
});

test("estimateTokens：汉字按 1 token/字（2026-10-28 换掉字数×1.5）", () => {
  assert.equal(estimateTokens("你好"), 2);
  assert.equal(estimateTokens("你好呀"), 3);
  assert.equal(estimateTokens("你好，"), 3); // 全角标点也算 1
});

test("estimateTokens：英文约 4 字符/token，不再按字数虚报", () => {
  assert.equal(estimateTokens("abc"), 1);          // 3 × 0.25 = 0.75 → 1
  assert.equal(estimateTokens("abcd"), 1);         // 4 × 0.25 = 1
  assert.equal(estimateTokens("abcdefgh"), 2);
  // 同一段英文，旧口径（字数×1.5）会贵 3 倍以上
  const en = "Continue the story in natural literary prose.";
  assert.ok(estimateTokens(en) * 3 < Math.ceil(Array.from(en).length * 1.5));
});

test("estimateTokens：emoji 按一个 code point 算", () => {
  // "🎨" 是单个 code point、两个 code unit；按 codePointAt 判断不会算成 2
  assert.equal(estimateTokens("🎨"), 1);
});

// ─────────────────────────── parseDebugHistory ───────────────────────────

test("parseDebugHistory：对象数组正常解析", () => {
  const out = parseDebugHistory('[{"role":"user","content":"嗨"},{"role":"assistant","content":"在"}]');
  assert.deepEqual(out, [
    { role: "user", content: "嗨" },
    { role: "assistant", content: "在" },
  ]);
});

test("parseDebugHistory：也兼容 [role, content] 数组形式", () => {
  const out = parseDebugHistory('[["user","嗨"],["assistant","在"]]');
  assert.deepEqual(out, [
    { role: "user", content: "嗨" },
    { role: "assistant", content: "在" },
  ]);
});

test("parseDebugHistory：坏 JSON / 非数组 → 空数组（不抛异常）", () => {
  assert.deepEqual(parseDebugHistory("这不是 JSON"), []);
  assert.deepEqual(parseDebugHistory('{"role":"user"}'), []);
  assert.deepEqual(parseDebugHistory(""), []);
});

test("parseDebugHistory：字段缺失用空串补齐", () => {
  const out = parseDebugHistory('[{"role":"user"},{}]');
  assert.deepEqual(out, [
    { role: "user", content: "" },
    { role: "", content: "" },
  ]);
});

// ─────────────────────────── splitPromptSections ───────────────────────────

test("splitPromptSections：空文本 → 空数组", () => {
  assert.deepEqual(splitPromptSections(""), []);
});

test("splitPromptSections：没有任何【】→ 整段算「系统提示词」", () => {
  const out = splitPromptSections("纯文本");
  assert.deepEqual(out, [{ name: "系统提示词", text: "纯文本" }]);
});

test("splitPromptSections：按【】切段，且第一段之前的内容算「基础指令」", () => {
  const out = splitPromptSections("开头一段\n【角色】甲和乙\n【世界观】城市");
  assert.deepEqual(out.map((s) => s.name), ["基础指令", "角色", "世界观"]);
  // 每段正文保留自己的【】前缀（界面按段着色时要用）
  assert.ok(out[1].text.startsWith("【角色】"), "段正文应保留【】前缀：" + out[1].text);
  assert.ok(out[2].text.includes("城市"));
});

test("splitPromptSections：第一段就是【】时没有「基础指令」段", () => {
  const out = splitPromptSections("【角色】甲");
  assert.deepEqual(out.map((s) => s.name), ["角色"]);
});

test("splitPromptSections：段正文里引用别的【段标】不算新段（2026-11-30）", () => {
  // 真实形态：【已知与未知】的结尾就是这句，按任意位置切会切出一个假「导演指令」段
  const text =
    "【已知与未知】…有名有姓的人和已确立的事不许编。除非本轮【导演指令】明确要求，以导演指令为准。\n\n【配合度】关系强度决定";
  const out = splitPromptSections(text);
  assert.deepEqual(out.map((s) => s.name), ["已知与未知", "配合度"]);
  assert.ok(
    out[0].text.includes("【导演指令】"),
    "那句正文应当留在上一段里，不该自成一段：" + out[0].text
  );
});

// ─────────────────────────── sectionColor / normRelState ───────────────────────────

test("sectionColor：认识的段名给对应颜色，不认识的给默认色", () => {
  assert.equal(sectionColor("角色甲"), "#8f6bff"); // 前缀匹配「角色」
  assert.equal(sectionColor("世界观设定"), "#37c978");
  assert.equal(sectionColor("完全没听说过的段"), "#5b8cff");
});

test("normRelState：只认三种状态，其余回落到「稳定」", () => {
  assert.equal(normRelState("稳定"), "稳定");
  assert.equal(normRelState("紧张"), "紧张");
  assert.equal(normRelState("破裂"), "破裂");
  assert.equal(normRelState("乱填的"), "稳定");
  assert.equal(normRelState(""), "稳定");
});

// ─────────────────────────── 导演指令 ───────────────────────────

test("parseDirector：没有标记 → 空串", () => {
  assert.equal(parseDirector("普通正文"), "");
  assert.equal(parseDirector(""), "");
});

test("parseDirector：取出指令内容（不含用户正文）", () => {
  assert.equal(parseDirector("〔导演指令〕让甲接受表白\n\n夏婉琴：好"), "让甲接受表白");
});

test("parseDirector：前导空白不影响识别", () => {
  assert.equal(parseDirector("   \n〔导演指令〕强制剧情\n\n正文"), "强制剧情");
});

test("stripDirector：没有标记 → 原样返回（不做 trim）", () => {
  assert.equal(stripDirector("普通正文"), "普通正文");
  assert.equal(stripDirector("  留白保留"), "  留白保留");
});

test("stripDirector：去掉指令部分，只留用户正文", () => {
  assert.equal(stripDirector("〔导演指令〕强制剧情\n\n夏婉琴：好"), "夏婉琴：好");
});

test("stripDirector：只有指令没有正文 → 空串", () => {
  assert.equal(stripDirector("〔导演指令〕只有指令"), "");
});

// ─────────────────────────── eventLabel / fmtNum ───────────────────────────

test("eventLabel：已知事件给中文名，未知给「其它事件」", () => {
  assert.equal(eventLabel("confession"), "表白");
  assert.equal(eventLabel("coerce"), "其它事件");
});

test("fmtNum：委托给 toLocaleString（本地化千分位）", () => {
  assert.equal(fmtNum(1234), (1234).toLocaleString());
  assert.equal(fmtNum(0), "0");
});

// ─────────────────────────── parseScriptBlocks ───────────────────────────

test("parseScriptBlocks：[角色名]台词 → 对话框，并记住说话人", () => {
  const blocks = parseScriptBlocks("[夏婉琴]你来了。", ["夏婉琴"]);
  assert.equal(blocks.length, 1);
  assert.equal(blocks[0].type, "dialog");
  assert.equal(blocks[0].name, "夏婉琴");
  assert.equal(blocks[0].text, "你来了。");
});

test("parseScriptBlocks：「名字：台词」→ 对话框（冒号形式）", () => {
  const blocks = parseScriptBlocks("宸熙：我在等你", ["宸熙"]);
  assert.equal(blocks[0].type, "dialog");
  assert.equal(blocks[0].name, "宸熙");
  assert.equal(blocks[0].text, "我在等你");
});

test("parseScriptBlocks：冒号后的「说/道/问」会被剥掉", () => {
  const blocks = parseScriptBlocks("宸熙说：我在等你", ["宸熙"]);
  assert.equal(blocks[0].name, "宸熙");
});

test("parseScriptBlocks：单独一行的角色名 → speaker 块", () => {
  const blocks = parseScriptBlocks("夏婉琴\n她抬起头", ["夏婉琴"]);
  assert.equal(blocks[0].type, "speaker");
  assert.equal(blocks[0].text, "夏婉琴");
});

test("parseScriptBlocks：整行圆括号 → 动作块", () => {
  const blocks = parseScriptBlocks("（她把杯子放下）", []);
  assert.equal(blocks[0].type, "action");
});

test("parseScriptBlocks：整行 *…* → 心声块（去掉星号）", () => {
  const blocks = parseScriptBlocks("*其实我很紧张*", []);
  assert.equal(blocks[0].type, "inner");
  assert.equal(blocks[0].text, "其实我很紧张");
});

test("parseScriptBlocks：普通句子 → 旁白", () => {
  const blocks = parseScriptBlocks("窗外下起了雨。", []);
  assert.equal(blocks[0].type, "narr");
});

test("parseScriptBlocks：空行被忽略，多段按顺序切块", () => {
  const blocks = parseScriptBlocks("（动作）\n\n[甲]台词\n\n旁白", ["甲"]);
  assert.deepEqual(blocks.map((b) => b.type), ["action", "dialog", "narr"]);
});

test("parseScriptBlocks：方括号里带句末标点 → 不走「[角色名]台词」分支", () => {
  // 已知行为（写测试时实测到的，**不是**理想行为，但先钉住，免得改坏了没人知道）：
  //   「[注：这是说明。]正文」里的名字含「。」→ 被「[角色名]台词」分支的正确性检查拒掉；
  //   随后落到「名字：台词」分支（冒号形式），于是 name 被解析成「[注」。
  //   也就是说它仍然是一个 dialog 块，只是说话人名字里带了方括号。
  // 真要修得改解析顺序（先识别方括号包裹的注记），属于行为变更，不在本轮重构范围。
  const blocks = parseScriptBlocks("[注：这是说明。]正文", []);
  assert.equal(blocks[0].type, "dialog");
  assert.equal(blocks[0].name, "[注");
  assert.equal(blocks[0].text, "这是说明。]正文");
});

test("parseScriptBlocks：空文本 → 空数组", () => {
  assert.deepEqual(parseScriptBlocks("", []), []);
});

// ─────────────────────────── computeBudget ───────────────────────────

function dbg(patch) {
  return Object.assign(
    { system_prompt: "", history_json: "[]", user_text: "", estimated_tokens: 0 },
    patch || {},
  );
}

test("computeBudget：dbg 为 null 时全空，但预算仍然可用", () => {
  const b = computeBudget(null, 0);
  assert.deepEqual(b.sysSections, []);
  assert.equal(b.tailSection, null);
  assert.deepEqual(b.history, []);
  assert.equal(b.lastUser, null);
  assert.equal(b.usedTokens, 0);
  assert.equal(b.inputBudget, 1); // ctxWindow=0 → max(0-4800, 1)
  assert.equal(b.remain, 1);
  assert.equal(b.pctUsed, 0);
});

test("computeBudget：优先用快照里后端算好的 input_budget", () => {
  const b = computeBudget(dbg({ input_budget: 1000, estimated_tokens: 250 }), 999999);
  assert.equal(b.inputBudget, 1000);
  assert.equal(b.usedTokens, 250);
  assert.equal(b.remain, 750);
  assert.equal(b.pctUsed, 25);
});

test("computeBudget：老快照没有 input_budget 时回退成窗口 ×0.8 − 4800", () => {
  const b = computeBudget(dbg({ input_budget: 0 }), 10000);
  assert.equal(b.inputBudget, 8000 - 4800);
});

test("computeBudget：最后一轮用户输入会被单独拆出来（不计入 priorHistory）", () => {
  const b = computeBudget(
    dbg({
      system_prompt: "【角色】甲",
      history_json: '[{"role":"user","content":"你好"}]',
      user_text: "新一句",
      estimated_tokens: 0,
      input_budget: 1000,
    }),
    1000,
  );
  assert.equal(b.lastUser.content, "你好");
  assert.deepEqual(b.priorHistory, []);
  assert.equal(b.histTokens, 0, "唯一的 user 消息被当成本次输入，不计入历史");
  assert.ok(b.sysTokens > 0);
  assert.ok(b.userTokens > 0);
});

test("computeBudget：estimated_tokens=0 的老快照回退成自算值，并标记 usedRecalculated", () => {
  // 旧行为（已修）：`usedTokens = dbg?.estimated_tokens ?? 自算值` —— 0 不是 nullish，
  // 老快照会显示"已用 0"。
  // 现行为（用户 2026-10-18 定）：0 也回退到自算值，并置 usedRecalculated = true，
  // 界面据此标注「老快照按当前口径重算」，避免把重算值当成历史真实用量。
  const b = computeBudget(
    dbg({ system_prompt: "【角色】甲", user_text: "新一句", estimated_tokens: 0, input_budget: 1000 }),
    1000,
  );
  assert.ok(b.usedTokens > 0, "应回退到自算值，而不是 0");
  assert.equal(b.usedTokens, b.sysTokens + b.histTokens + b.userTokens, "回退值 = 三个分项之和");
  assert.equal(b.usedRecalculated, true, "要标记成'重算'，界面才会提示");
  assert.equal(b.inputBudget, 1000, "input_budget 仍优先用快照值");
});

test("computeBudget：正常快照不标记重算", () => {
  const b = computeBudget(dbg({ system_prompt: "【角色】甲", estimated_tokens: 250, input_budget: 1000 }), 1000);
  assert.equal(b.usedTokens, 250, "快照有值就用快照值");
  assert.equal(b.usedRecalculated, false, "不是重算，不该有标注");
});

test("computeBudget：历史最后一条不是 user 时，全部计入 priorHistory", () => {
  const b = computeBudget(
    dbg({
      history_json: '[{"role":"user","content":"a"},{"role":"assistant","content":"b"}]',
      user_text: "c",
    }),
    1000,
  );
  assert.equal(b.lastUser, null);
  assert.equal(b.priorHistory.length, 2);
  assert.equal(b.histTokens, estimateTokens("a") + estimateTokens("b"));
  assert.ok(b.userTokens > 0, "没有 lastUser 时用 dbg.user_text 估 token");
});

test("computeBudget：尾部块单独成节并计入 sysTokens", () => {
  const b = computeBudget(dbg({ system_prompt: "【角色】甲", tail_block: "尾部说明" }), 1000);
  assert.equal(b.tailSection.name, "上下文更新（尾部）");
  assert.equal(b.tailSection.text, "尾部说明");
  assert.ok(b.sysTokens >= estimateTokens("尾部说明"));
});

test("computeBudget：pctUsed 上限 100，remain 不为负", () => {
  const b = computeBudget(dbg({ input_budget: 100, estimated_tokens: 500 }), 1000);
  assert.equal(b.pctUsed, 100);
  assert.equal(b.remain, 0);
});

// ───────────────────── 表态标记（协议，2026-10-26）─────────────────────

test("stripStanceMarker：剥掉最后一行标记，正文原样保留", () => {
  assert.equal(
    stripStanceMarker("（她别过脸）「别说了。」\n〔态度:拒绝〕"),
    "（她别过脸）「别说了。」"
  );
  assert.equal(stripStanceMarker("（她笑）「嗯。」\n\n〔态度：接受〕。"), "（她笑）「嗯。」", "全角冒号 + 句末句号也剥");
});

test("stripStanceMarker：正文中间出现的同款字样不误删", () => {
  assert.equal(
    stripStanceMarker("她说〔态度:拒绝〕这个词\n后面还有"),
    "她说〔态度:拒绝〕这个词\n后面还有"
  );
});


// 2026-10-27：表外值（模型自创的「冷淡」）也必须剥 —— 解析可以不认，展示不能露。
test("stripStanceMarker：表外值也剥（〔态度:冷淡〕）", () => {
  assert.equal(
    stripStanceMarker("（她把脸别开）「先把手拿开。」\n〔态度:冷淡〕"),
    "（她把脸别开）「先把手拿开。」"
  );
  assert.equal(stripStanceMarker("正文\n〔态度 冷淡〕"), "正文", "没冒号、只有空格也剥");
  assert.equal(isStanceMarkerLine("〔态度:冷淡〕"), true, "形状对就算（值不认识是解析的事）");
});
test("isStanceMarkerLine：只认整行、短的", () => {
  assert.equal(isStanceMarkerLine("〔态度:接受〕"), true);
  assert.equal(isStanceMarkerLine("  〔态度:拒绝〕  "), true);
  assert.equal(isStanceMarkerLine("正文里说〔态度:拒绝〕"), false);
  assert.equal(isStanceMarkerLine("· `[角色名]“台词”` 模板"), false);
});

// ───────────────────── 引号台词的说话人推断（2026-12-15）─────────────────────
// 实机反馈：321 第 1 天「（夏婉琴抬眼打量…）\n“不知道名字也敢来打招呼？”」被渲染成 AI。
// 规则：引号后没有「她说」时 → 取最近的"说话人行"（cur），再退到描述行里提到的角色（lastChar）。
test("parseScriptBlocks：引号台词没有「她说」时，沿用上一行动作里的角色名", () => {
  const blocks = parseScriptBlocks(
    "（夏婉琴抬眼打量了一下面前的人）\n“不知道名字也敢来打招呼？”",
    ["夏婉琴"]
  );
  assert.equal(blocks[1].type, "dialog");
  assert.equal(blocks[1].name, "夏婉琴");
});

test("parseScriptBlocks：上一句 [名字] 台词之后，光秃秃的引号台词也归它", () => {
  const blocks = parseScriptBlocks("[夏婉琴]“你来了。”\n“快坐。”", ["夏婉琴"]);
  assert.equal(blocks[1].type, "dialog");
  assert.equal(blocks[1].name, "夏婉琴");
});

test("parseScriptBlocks：没有任何出处时仍回退 AI（不要乱猜）", () => {
  const blocks = parseScriptBlocks("“你好。”", []);
  assert.equal(blocks[0].type, "dialog");
  assert.equal(blocks[0].name, "AI");
  const noNames = parseScriptBlocks("（她抬起头）\n“你好。”", []);
  assert.equal(noNames[1].name, "AI");
});