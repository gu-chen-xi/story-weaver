// 深色主题色板（参考 STORY DECK 原型 v1）。
// 所有界面颜色都应从这里取，不要在组件里写死色值。
//
// 规范和用途见 docs/dev/DESIGN.md：色名、禁区、对比度实测都在那份。
// 加新色之前先读它 —— 别在这里随手加，加了就有人会乱用。

import { expectedError } from "./lib/errors";

export const T = {
  // ── 中性（冷灰，H 215–225°，S 9–24%）─────────────────────────
  // 从暗到亮是一条连续的色阶，名字按"层次"取，不按亮度取。
  win: "#16181d", // 窗口底
  inset: "#12141a", // 凹槽：进度条槽、缩略图底（比 win 更暗）
  fill: "#191c22", // 控件底：input / select / textarea / button
  panel: "#1c1f26", // 面板、卡片
  raise: "#20242d", // 浮起 / hover 底
  panel2: "#22262f", // 二级面板
  lineSoft: "#262a33", // 轻分隔线
  panel3: "#2a2f3a", // 三级面板、hover 描边
  line: "#2e333d", // 主分隔线、控件描边
  lineStrong: "#3a3f4b", // 弹窗 / 浮层描边

  // ── 文字 ────────────────────────────────────────────────────
  // text3 对比度 3.90:1，**不可作正文**（DESIGN.md §5）：只能装饰或非文本。
  text1: "#e8eaf0",
  text2: "#a3a9b8",
  text3: "#6f7686",

  // ── 暖色族（品牌橙 + 琥珀副层，H 20–39°）─────────────────────
  accent: "#FF7A18", // 唯一品牌橙：主按钮、选中态、当前"下一步"
  accentHi: "#ff9a45", // 主按钮渐变的亮端
  accentSoft: "rgba(255,122,24,.14)", // 橙色浅底（选中背景）
  onAccent: "#231505", // 橙底上的文字：暖棕，不是纯黑（DESIGN.md §3.2）
  amber: "#ffd27d", // AI 生成标注、强调后缀
  gold: "#e3c07a", // 金色标题（提示词对比）—— 不承担警告语义

  // ── 功能色（不是品牌色，面积要克制）─────────────────────────
  info: "#5b8cff", // 数据/统计、理智值、存疑态、提示词分区标签
  infoSoft: "#8ab4ff", // info 浅版（对话角色名）
  teal: "#4f8fb8", // 低饱和青（S 42.5%）：比 info 更沉的分区标记
  purple: "#8f6bff", // 角色/关系分区；对比度 4.83:1，只当标签/小色块
  purpleSoft: "#b79bff", // 紫色浅版，与 purple 同色相、明度 +9 档
  // 2026-11-30 收口：**遮罩**与**主弹窗阴影**是唯一真有复用的两组（各 12 / 11 处）。
  // 其余 13 种阴影形态、11 种半透明黑背景各只有 1~2 处 —— 那是"每处调的手感"，
  // 登记在 DESIGN.md §6，保持裸值。判断标准同提醒条：**有没有第二处在用**。
  scrim: "rgba(0,0,0,.55)", // 弹窗遮罩（12 处）
  shadowModal: "0 30px 80px rgba(0,0,0,.6)", // 弹窗主阴影（11 处）

  // ── 语义色 ──────────────────────────────────────────────────
  // danger 与 accent 色相只差 22.6°，语义**必须**带符号（DESIGN.md §4 规则三）。
  ok: "#37c978",
  warn: "#f5b544",
  danger: "#f0554d",

  // ── 语义提醒条（DESIGN.md §3.4，**视觉冻结**）───────────────
  // 值原样搬自各弹窗（检查报告 / 合规确认 / 双池对比 / Key 测试），一个字节不改，只改名字。
  // 绿 = 通过、红 = 有问题；必须带 ✅ / ⚠，别用在「报告结论」以外的场合。
  okSoft: "rgba(55,201,120,.08)", // 绿底
  okLine: "rgba(55,201,120,.35)", // 绿描边
  okText: "#6fd39b", // 绿字
  dangerSoft: "rgba(240,85,77,.08)", // 红底
  dangerLine: "rgba(240,85,77,.3)", // 红描边
  dangerText: "#ff8c85", // 红字
  // 2026-11-30 收口：这两个是**唯一有复用**的变体（各 4 处）。
  // 其余的（.05 / .1 / .12 / .14 / .45 / .65、绿字 3 值、红字 5 值）各只有 1 处，
  // 是"每处调的手感"而非重复 —— 登记在 DESIGN.md §3.4 的合法变体表里，保持裸值。
  dangerLineMid: "rgba(240,85,77,.4)", // 红描边·中（4 处：立绘/提案/设置）
  dangerLineStrong: "rgba(240,85,77,.55)", // 红描边·强（4 处：设置页输入框）

  aiBubble: "#23272f", // AI 对话气泡底
};

/**
 * 主按钮配方：`linear-gradient(135deg, accent, accentHi)`。
 *
 * 曾经在全仓 22 处一字不差地重复这个字符串；改渐变时漏一处就会花。
 * 新代码一律用这个常量，别再手拼。
 */
export const GRAD_ACCENT = "linear-gradient(135deg,#FF7A18,#ff9a45)";

// ===== 外观主题（2026-12-17）=====
//
// 三套：**经典**（冷灰，默认；上面 T 的字面量就是它）/ **温馨**（暖棕底）/ **大肥鱼蓝**（深海蓝底）。
// 两套新主题**只动「背景 / 表面 / 文字」那一组 token** —— accent（品牌橙）等保持经典值：
// 组件里还有不少按经典橙写的 `rgba(255,122,24,…)` 暖色配方，换 accent 会半橙半蓝。
//
// 运行时 `T` 是**可变对象**：`applyTheme()` 先把经典值写回、再叠上所选主题的覆盖。
// 组件渲染时读 `T.xxx`（没有 memo 住颜色），所以「切换 → 重新加载界面」就整体生效。
// 切换入口：设置弹窗的「🎨 外观主题」（存 localStorage `ai.theme`，main.tsx 启动时读）。

export type ThemeId = "classic" | "warm" | "blue";

/** 主题列表（设置页的按钮） */
export const THEMES: { id: ThemeId; label: string; hint: string }[] = [
  { id: "classic", label: "经典 · 冷灰", hint: "原来的深色（默认）" },
  { id: "warm", label: "温馨 · 暖棕", hint: "暖色背景：像灯下翻书" },
  { id: "blue", label: "大肥鱼蓝 · 深海", hint: "深海蓝背景：大肥鱼的颜色" },
];

/**
 * 两套新配色：**只覆盖背景 / 表面 / 文字**（win / inset / fill / panel / raise / panel2 /
 * lineSoft / panel3 / line / lineStrong / text1-3 / aiBubble）。其它 token 沿用经典值。
 * 对比度：text1 / text2 / text3 对 win 分别约 15 / 8~9 / 4.4~5.5（均 ≥ 经典）。
 */
export const THEME_OVERRIDES: Record<Exclude<ThemeId, "classic">, Partial<typeof T>> = {
  warm: {
    win: "#1a1512", inset: "#14100d", fill: "#221b16", panel: "#251d17", raise: "#2b221b",
    panel2: "#2e241d", lineSoft: "#342a21", panel3: "#3a2e24", line: "#42352a", lineStrong: "#54453a",
    text1: "#f2e9dd", text2: "#c0ad9b", text3: "#8d7a69",
    aiBubble: "#2a211a",
  },
  blue: {
    win: "#0f1a2b", inset: "#0a1420", fill: "#152437", panel: "#182a40", raise: "#1c3149",
    panel2: "#203853", lineSoft: "#243c58", panel3: "#284665", line: "#2f5072", lineStrong: "#3f6590",
    text1: "#e6f0fc", text2: "#a9bdd6", text3: "#7893b3",
    aiBubble: "#1a2e47",
  },
};

const BASE_T: typeof T = { ...T };
const THEME_KEY = "ai.theme";

let currentTheme: ThemeId = "classic";

/** 当前主题 id */
export function currentThemeId(): ThemeId {
  return currentTheme;
}

/** 读上次选的主题（localStorage 不可用 / 值不认识 → 经典） */
export function loadStoredTheme(): ThemeId {
  try {
    const raw = localStorage.getItem(THEME_KEY);
    if (raw === "classic" || raw === "warm" || raw === "blue") return raw;
  } catch (e) {
    expectedError("读主题偏好失败（localStorage 不可用）→ 用经典色板", e);
  }
  return "classic";
}

/** 存主题偏好 */
export function saveTheme(id: ThemeId): void {
  try {
    localStorage.setItem(THEME_KEY, id);
  } catch (e) {
    expectedError("写主题偏好失败（localStorage 不可用）→ 本次仍生效", e);
  }
}

/** 把当前色板切成某个主题（直接改 T 的字段；调用方负责让界面重渲染）。 */
export function applyTheme(id: ThemeId): void {
  Object.assign(T, BASE_T);
  if (id !== "classic") Object.assign(T, THEME_OVERRIDES[id]);
  currentTheme = id;
  // global.css 里 html / body 的底色是字面量（防首帧闪白）；这里跟着主题改，盖住那两条。
  if (typeof document !== "undefined") {
    document.documentElement.style.background = T.win;
    document.documentElement.style.color = T.text1;
    document.body.style.background = T.win;
    document.body.style.color = T.text1;
  }
}
