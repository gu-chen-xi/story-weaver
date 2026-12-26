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

  // ── 暖色族（经典 = 品牌橙 + 琥珀副层，H 20–39°；各主题的 accent 见 THEME_OVERRIDES）──
  accent: "#FF7A18", // 主强调色（经典 = 品牌橙）：主按钮、选中态、当前"下一步"；每套主题只有这一个强调色
  accentHi: "#ff9a45", // 主按钮渐变的亮端
  accentSoft: "rgba(255,122,24,.14)", // 强调浅底（选中背景 / 用户气泡底）
  onAccent: "#231505", // 强调实色块上的文字（经典 = 橙底上的暖棕，不是纯黑；DESIGN.md §3.2）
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
  appBg: "#16181d", // 应用根背景（主题可给渐变；经典 = 同 win 的纯色）
  navBg: "#1c1f26", // 侧栏 / 导航栏底（经典 = panel）
  inner: "#d9a7bd", // 内心独白的玫瑰色
  innerLine: "rgba(217,167,189,.45)", // 内心独白左侧竖线
};

/**
 * 主按钮配方：`linear-gradient(135deg, accent, accentHi)`。
 *
 * 曾经在全仓 22 处一字不差地重复这个字符串；改渐变时漏一处就会花。
 * 新代码一律用这个常量，别再手拼。
 *
 * 2026-12-26：改成 `let` + applyTheme 里重算 —— 跟着当前主题的 accent / accentHi 走，
 * 不再永远是经典橙（否则新配色下主按钮还是橙的 = 两个强调色）。
 * 用它的地方都在组件渲染时读（没有模块级快照）；切主题本来就是重新加载页面，所以没问题。
 */
export let GRAD_ACCENT = "linear-gradient(135deg,#FF7A18,#ff9a45)";

// ===== 外观主题（2026-12-17，二版：按用户 theme-preview.html 的 4 套「新配色」）=====
//
// 五套：经典（冷灰，默认）/ 暖驼纸·浅 / 雾蓝纸·浅 / 炭褐夜·深 / 墨青夜·深。
// 四套新配色来自用户做的 theme-preview.html（新增 appBg / navBg / inner / innerLine 四个 token）。
// 规则：**一个界面最多一个强调色** —— 主强调色只有 accent；preview 的 accent2 只当 accentHi
// （主按钮渐变的终点），不再多一套强调色。inner / innerLine 是「内心独白」的玫瑰色，不是强调色。
//
// 运行时 T 是可变对象：applyTheme(id) 先把经典值写回，再叠 THEME_OVERRIDES[id]。

export type ThemeId = "classic" | "paper" | "haze" | "coal" | "night";

/** 主题列表（设置页的按钮） */
export const THEMES: { id: ThemeId; label: string; hint: string }[] = [
  { id: "classic", label: "经典 · 冷灰", hint: "原来的深色（默认）" },
  { id: "paper", label: "暖驼纸 · 浅", hint: "浅奶油纸底 + 暖光；主色 灰驼棕" },
  { id: "haze", label: "雾蓝纸 · 浅", hint: "冷灰白纸底；主色 灰蓝" },
  { id: "coal", label: "炭褐夜 · 深", hint: "近黑咖底 + 赤陶橙" },
  { id: "night", label: "墨青夜 · 深", hint: "近黑蓝底 + 雾青" },
];

/** 四套新配色（值来自用户 theme-preview.html 的「新配色」；accent2 → accentHi） */
export const THEME_OVERRIDES: Record<Exclude<ThemeId, "classic">, Partial<typeof T>> = {
  paper: {
    appBg: "linear-gradient(170deg,#f8f2e8 0%,#f1e9dc 55%,#ede4d4 100%)",
    win: "#f1e9dc",
    navBg: "#e5d6bf",
    panel: "#fffdf8",
    raise: "#fffefb",
    panel2: "#f5eee2",
    panel3: "#e9dfcf",
    fill: "#faf5ec",
    inset: "#e8ddcc",
    aiBubble: "#fffdf8",
    lineSoft: "#eae1d1",
    line: "#dbceb9",
    lineStrong: "#c2b094",
    text1: "#33291d",
    text2: "#5d4e3c",
    text3: "#6b5842",
    accent: "#755231",
    accentHi: "#8f6c44",
    accentSoft: "#e4d3b8",
    onAccent: "#fffaf0",
    inner: "#97525f",
    innerLine: "rgba(151,82,95,.45)",
    ok: "#4a6d4a",
    okSoft: "#e7ecdd",
    warn: "#8a641c",
    danger: "#a8453a",
    dangerSoft: "#f3e2da",
    info: "#4d6f9e",
    purple: "#715a94",
    teal: "#487274",
    shadowModal: "0 12px 28px rgba(96,74,48,.13)",
    infoSoft: "#4d6f9e",
    purpleSoft: "#715a94",
    amber: "#8a641c",
    gold: "#755231",
    okLine: "#4a6d4a",
    okText: "#4a6d4a",
    dangerLine: "#a8453a",
    dangerText: "#a8453a",
    dangerLineMid: "#a8453a",
    dangerLineStrong: "#a8453a",
  },
  haze: {
    appBg: "linear-gradient(170deg,#f4f7fa 0%,#edf1f6 55%,#e8edf3 100%)",
    win: "#edf1f6",
    navBg: "#dde4ec",
    panel: "#fcfdfe",
    raise: "#fefeff",
    panel2: "#eef2f6",
    panel3: "#dfe6ee",
    fill: "#f7f9fb",
    inset: "#dbe3ec",
    aiBubble: "#fcfdfe",
    lineSoft: "#e3e9f0",
    line: "#d0d9e3",
    lineStrong: "#b3c0ce",
    text1: "#1f2a36",
    text2: "#4a5868",
    text3: "#556477",
    accent: "#3c5d84",
    accentHi: "#4f7199",
    accentSoft: "#d7e1ec",
    onAccent: "#f7fafc",
    inner: "#8a4a6b",
    innerLine: "rgba(138,74,107,.45)",
    ok: "#3a6e54",
    okSoft: "#e2ece7",
    warn: "#87641f",
    danger: "#a6423c",
    dangerSoft: "#f6e7e5",
    info: "#3a6aa8",
    purple: "#65589c",
    teal: "#3b7484",
    shadowModal: "0 12px 28px rgba(52,74,102,.14)",
    infoSoft: "#3a6aa8",
    purpleSoft: "#65589c",
    amber: "#87641f",
    gold: "#3c5d84",
    okLine: "#3a6e54",
    okText: "#3a6e54",
    dangerLine: "#a6423c",
    dangerText: "#a6423c",
    dangerLineMid: "#a6423c",
    dangerLineStrong: "#a6423c",
  },
  coal: {
    appBg: "linear-gradient(170deg,#1c1510 0%,#15100c 55%,#0f0b08 100%)",
    win: "#15100c",
    navBg: "#2f241b",
    panel: "#231b15",
    raise: "#2a211a",
    panel2: "#2e241c",
    panel3: "#3a2d22",
    fill: "#211913",
    inset: "#120d09",
    aiBubble: "#261e16",
    lineSoft: "#33271c",
    line: "#403125",
    lineStrong: "#5a4636",
    text1: "#f3e8da",
    text2: "#c9b6a3",
    text3: "#a28e7a",
    accent: "#d3874f",
    accentHi: "#e8a065",
    accentSoft: "#3b2a1c",
    onAccent: "#1d0f05",
    inner: "#f2a58e",
    innerLine: "rgba(242,165,142,.42)",
    ok: "#63b27a",
    okSoft: "#1f2b1d",
    warn: "#e0b25f",
    danger: "#e0705f",
    dangerSoft: "#3a2019",
    info: "#86a8d6",
    purple: "#b39bd6",
    teal: "#78b0b8",
    shadowModal: "0 14px 34px rgba(0,0,0,.45)",
    infoSoft: "#86a8d6",
    purpleSoft: "#b39bd6",
    amber: "#e0b25f",
    gold: "#d3874f",
    okLine: "#63b27a",
    okText: "#63b27a",
    dangerLine: "#e0705f",
    dangerText: "#e0705f",
    dangerLineMid: "#e0705f",
    dangerLineStrong: "#e0705f",
  },
  night: {
    appBg: "linear-gradient(170deg,#122030 0%,#0c1722 55%,#08111a 100%)",
    win: "#0c1722",
    navBg: "#24394f",
    panel: "#182733",
    raise: "#1f3040",
    panel2: "#223545",
    panel3: "#2a4054",
    fill: "#121f2c",
    inset: "#09131c",
    aiBubble: "#1a2a38",
    lineSoft: "#25394b",
    line: "#30495f",
    lineStrong: "#48657f",
    text1: "#e8f0f7",
    text2: "#aebfce",
    text3: "#90a5b7",
    accent: "#85b7c2",
    accentHi: "#a3ccd6",
    accentSoft: "#22384a",
    onAccent: "#07181d",
    inner: "#f0a8b8",
    innerLine: "rgba(240,168,184,.42)",
    ok: "#66bc8f",
    okSoft: "#1a2f2b",
    warn: "#e3b968",
    danger: "#e87a72",
    dangerSoft: "#382325",
    info: "#84aee0",
    purple: "#b3a0e0",
    teal: "#7fbfd0",
    shadowModal: "0 14px 34px rgba(0,0,0,.48)",
    infoSoft: "#84aee0",
    purpleSoft: "#b3a0e0",
    amber: "#e3b968",
    gold: "#85b7c2",
    okLine: "#66bc8f",
    okText: "#66bc8f",
    dangerLine: "#e87a72",
    dangerText: "#e87a72",
    dangerLineMid: "#e87a72",
    dangerLineStrong: "#e87a72",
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
    if (raw === "classic" || raw === "paper" || raw === "haze" || raw === "coal" || raw === "night") return raw;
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
  // 2026-12-26：主按钮渐变跟着主题（accent → accentHi）
  GRAD_ACCENT = `linear-gradient(135deg,${T.accent},${T.accentHi})`;
  if (typeof document !== "undefined") {
    document.documentElement.style.background = T.appBg;
    document.documentElement.style.color = T.text1;
    document.body.style.background = T.appBg;
    document.body.style.color = T.text1;
  }
}

// 2026-12-26：**模块一加载就套上已存的主题**。
// 为什么：像 SECTION_COLORS / TimelineTree 的 PALETTE 这些"模块级常量"在 import 时就把 T 的值抄走了；
// 之前只在 main.tsx 里 applyTheme（import 全部跑完之后）→ 它们永远停在经典色。
// 这里在 theme.ts 自己求值完的瞬间就套好 —— 别的模块随后读 T 拿到的就是正确主题。
// 浏览器里有 localStorage；Node（单测）里没有 → 跳过，T 保持经典。
if (typeof localStorage !== "undefined") applyTheme(loadStoredTheme());
