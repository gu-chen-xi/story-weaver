// 「StoryPanel」页（从 App.tsx 拆分，2026-10-17）。
//
// 拆分方式：视图 + 本页专属的 state/处理函数一起下沉（见 ROADMAP §10.66）。
// 只保留跨页共享项作为 props。

import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { createPortal } from "react-dom";
import type { AppView } from "../types";
import { cleanBubbleBody, parseDirector, parseScriptBlocks, stripCostMarker, stripDirector, stripStanceMarker } from "../lib/parse";
import { findSensitive, sanitizeText } from "../lib/sensitive";
import { T } from "../theme";
import { Icon } from "../components/icons";
import { dayNoOf, pickGap } from "../lib/timelineDates";
import { DayStrip } from "./DayStrip";
import type { BranchDto, Character, PardonRequest, Story, TimelineNodeDto } from "../types";
import { invoke } from "@tauri-apps/api/core";
import { expectedError, reportError } from "../lib/errors";
import { useConfirm } from "../confirm";
import { failureOf } from "../lib/failure";

// 气泡正文的**唯一显示出口**：剥掉导演/代价/立场标记之后，再过一遍敏感词掩码。
// 为什么渲染层还要再做一次（2026-11-01）：
//   库里的 AI 原文是**不过滤**存进去的（数据要真实），而生成结束时 chat-done 会从库里整份重读，
//   于是流式期间那几百毫秒的 *** 会被原文盖掉 —— 表现为"生成完又变回脏字，切走再回来还是脏字"。
//   sanitizeText 内部带缓存，同一条消息反复渲染不会重复扫。
// 2026-11-04：流式失败时后端把「〔失败原因〕xxx」追加在正文末尾 ——
// 正文里要剥掉这一段（它不进正文），单独用红色小字显示在气泡底部。

// 2026-12-07：这串组合搬进 `messageBubbles.js::cleanBubbleBody`（**手机端也调它**），
// 两边看到的正文从此一致；这里只把打码函数传进去。
const cleanBody = (content: string) => cleanBubbleBody(content, sanitizeText);

export type ViewName = AppView;

export type StoryPanelProps = {
  branches: BranchDto[];
  chars: Character[];
  currentBranchId: string | null;
  currentStory: Story | null;
  loadBranches: (storyId: number) => Promise<void>;
  loadChars: (storyId: number) => Promise<void>;
  /// 2026-11-05：日结抽到新实体后要刷新提案，左侧导航的「待确认」红点才会亮
  loadProposals: () => Promise<void>;
  loadRelations: (storyId: number) => Promise<void>;
  loadTimelineAndMessages: (storyId: number, nodeId?: number, branchOverride?: string | null) => Promise<void>;
  loadWorlds: (storyId: number) => Promise<void>;
  messages: { id: number; role: string; content: string; mode: string; created_at: string; tod?: string }[];
  node: { id: number; date_label: string } | null;
  setBranchDialog: Dispatch<SetStateAction<{ open: boolean; name: string; forkNodeId: number | null; busy: boolean }>>;
  setBranchEdit: Dispatch<SetStateAction<{ id: string; name: string; note: string; busy: boolean } | null>>;
  setCurrentBranchId: Dispatch<SetStateAction<string | null>>;
  setMsg: Dispatch<SetStateAction<string>>;
  switchBranch: (branchId: string | null) => Promise<void>;
  timelineNodes: TimelineNodeDto[];
  /// 头部要 portal 出去的宿主节点（App 提供，位于滚动容器外面）
  headerEl: HTMLDivElement | null;
  /// 空档（相邻两天之间的"无事件"区间）：`{ from: 前一天, to: 后一天 }`
  timeGaps: () => { from: number; to: number }[];
  /// 删除某一天（连带它的消息；内部有 confirm）
  removeNode: (nodeId: number, label: string) => Promise<void>;
  /// 打开「在这段里插入事件」弹窗
  setGapPrompt: Dispatch<SetStateAction<{ from: number; to: number; day: string; title: string } | null>>;
  /// 赦免请求（挂在对应 AI 回复下面的盒子；不进剧情历史）
  pardons: PardonRequest[];
};

export function StoryPanel(props: StoryPanelProps) {
  const confirm = useConfirm();
  const { branches, chars, currentBranchId, currentStory, loadBranches, loadChars, loadProposals, loadRelations, loadTimelineAndMessages, loadWorlds, messages, node, setBranchDialog, setBranchEdit, setCurrentBranchId, setMsg, switchBranch, timelineNodes, pardons, headerEl, timeGaps, setGapPrompt, removeNode,
} = props;
  // 「编辑」框按内容自适应高度（2026-10-26 用户要求"正常大小"）：
  // 短消息就一行高，长消息最多长到窗口 40%，再长就在框里滚 —— 不再是固定 80px 起步的大空块。
  const [editingId, setEditingId] = useState<number | null>(null);
  const [editText, setEditText] = useState("");
  const cancelEdit = () => {
    setEditingId(null);
    setEditText("");
  };
  const editRef = useRef<HTMLTextAreaElement | null>(null);
  useEffect(() => {
    const el = editRef.current;
    if (!el) return;
    el.style.height = "auto";
    const cap = Math.round(window.innerHeight * 0.4);
    el.style.height = Math.min(el.scrollHeight, cap) + "px";
  }, [editText, editingId]);

  // ===== 从 App.tsx 搬进来的本页状态与处理函数 =====
  const removeBranch = async (b: BranchDto) => {
    if (!currentStory) return;
    if (!(await confirm({
      title: "删除分支",
      body: `删除分支「${b.name}」？\n\n· 会删掉这条分支自己的 ${b.node_count ?? 0} 个节点及其对话\n· 分叉点及之前的共享历史不受影响\n· 主线不受影响\n\n此操作不可撤销。`,
      danger: true,
    }))) return;
    try {
      const msg = await invoke<string>("delete_branch", {
        storyId: String(currentStory.id), branchId: b.id,
      });
      setMsg("🗑 " + msg);
      // 若删的正是当前分支 → 后端已把记录归主线，这里同步界面
      if (currentBranchId === b.id) setCurrentBranchId(null);
      await loadBranches(currentStory.id);
      await loadChars(currentStory.id);
      await loadWorlds(currentStory.id);
      await loadRelations(currentStory.id);
      await loadTimelineAndMessages(currentStory.id, undefined, currentBranchId === b.id ? null : currentBranchId);
    } catch (e) {
      setMsg(reportError("删除分支", e, { silent: true }));
    }
  };
  const openBranchDialog = (forkNodeId?: number) => {
    setBranchDialog({ open: true, name: "", forkNodeId: forkNodeId ?? node?.id ?? null, busy: false });
  };
  const makeDaySummary = async (force = false) => {
    if (!currentStory || !node) return;
    try {
      setMsg("📝 正在生成日摘要…");
      const s = await invoke<string | null>("generate_day_summary", {
        storyId: String(currentStory.id), nodeId: node.id, force,
      });
      if (s) {
        setMsg("📝 日摘要已生成");
        await loadTimelineAndMessages(currentStory.id, node.id);
      } else {
        setMsg("ℹ 这天已有摘要（生成一次即固化，不再回改）");
      }
    } catch (e) {
      setMsg(reportError("生成日摘要", e, { silent: true }));
    }
  };
  const addNextDay = async () => {
    if (!currentStory) return;
    // 日结（2026-10-29）：翻篇前先让这一天收尾（摘要 + 作息三态）。
    // 没有剧情→后端直接跳过、不调模型；失败也不阻塞"下一天"。
    const prevNodeId = node?.id ?? null;
    try {
      const n = await invoke<{ id: number; date_label: string }>("create_next_day_node", {
        storyId: String(currentStory.id),
        // 两个都传：**branchId 是准的**（用户当前所在分支），afterNodeId 只是"父节点提示"。
        //
        // 后端规则（2026-10-17 修）：只有 afterNodeId **确实挂在某条分支上**时才用它推导分支；
        // 若它是**共享历史**（branch_id IS NULL，例如刚建好的分支，其"最后一个节点"就是分叉点），
        // 一律采用 branchId —— 否则新分会建到主线里（用户实测：建了分支，点「下一天」主线多一天）。
        afterNodeId: node?.id ?? null,
        branchId: currentBranchId,
      });
      // 新节点一定属于当前分支，按它切过去（loadTimelineAndMessages 会校验归属）
      await loadTimelineAndMessages(currentStory.id, n.id, currentBranchId);
      setMsg(`✅ 已创建 ${n.date_label}`);
      if (prevNodeId) {
        try {
          const r = await invoke<{
            day_label: string; summary: string | null; skipped: string | null; new_entities?: string[];
            applied: { dim: string; delta: number; new: number; kind: string }[];
          }>("close_day", { storyId: String(currentStory.id), nodeId: prevNodeId });
          // 2026-11-05：日结可能顺手抽到新实体 —— 刷新提案，左侧「待确认」红点立刻亮
          if (r.new_entities?.length) void loadProposals();
          const DIM: Record<string, string> = { stamina: "体力", sanity: "理智", screen: "存在感" };
          if (r.applied.length) {
            const detail = r.applied.map((c) => `${c.kind} · ${DIM[c.dim] ?? c.dim} ${c.delta > 0 ? "+" : ""}${c.delta} → ${c.new}`).join(" · ");
            setMsg(`📝 日结（${r.day_label}）：${detail}`);
            // 日结改的是库里的数值，监视器/角色卡读的是 chars —— 不重拉就停在旧值（用户实测）
            await loadChars(currentStory.id);
            // 日结改的是库里的数值，监视器/角色卡读的是 chars —— 不重拉就停在旧值（用户实测）
            await loadChars(currentStory.id);
          } else if (r.skipped) {
            setMsg(`日结跳过：${r.skipped}`);
          } else if (!r.skipped && r.day_label) {
            setMsg(`📝 日结（${r.day_label}）：普通的一夜，数值不变`);
            if (r.new_entities?.length) {
              setMsg(`🧩 日结顺手抽到 ${r.new_entities.length} 条新东西（${r.new_entities.join("、")}），已进「提案」等确认；日结：普通的一夜`);
            }
          }
        } catch (e) {
          expectedError("日结失败，不阻塞下一天", e);
        }
      }
    } catch (e) {
      setMsg(reportError("创建下一天", e, { silent: true }));
    }
  };
  /// 删除一组「我 + 紧随其后的 AI 回复」（2026-10-18 用户定的删除单位）。
  ///
  /// 为什么按一组删：单删用户消息会留下"没有提问的回复"，单删 AI 回复会留下"没人回答的提问"，
  /// 两种都会让历史错乱。所以以**一轮对话**为单位。
  ///
  /// 边界：用户消息后面可能跟多条 AI 回复（重生成/中断续写）→ 一并删；
  ///       后面没有 AI 回复（请求失败被撤销过）→ 只删这一条；永远不动下一轮。
  const deletePair = async (m: { id: number; role: string }) => {
    if (!currentStory || !node) return;
    const idx = messages.findIndex((x) => x.id === m.id);
    if (idx < 0) return;
    const ids: number[] = [m.id];
    for (let i = idx + 1; i < messages.length; i++) {
      if (messages[i].role === "user") break;   // 到了下一轮 → 停
      ids.push(messages[i].id);
    }
    const aiCount = ids.length - 1;
    const tip = aiCount > 0
      ? `删除这一组对话？\n\n· 你的这条消息 + 紧随其后的 ${aiCount} 条 AI 回复\n· 不可撤销（后面的对话不受影响）`
      : `删除这条消息？\n\n· 它后面没有 AI 回复\n· 不可撤销`;
    if (!(await confirm({ title: "删除消息", body: tip, danger: true }))) return;
    try {
      for (const id of ids) {
        await invoke("delete_message", { storyId: String(currentStory.id), messageId: id });
      }
      await loadTimelineAndMessages(currentStory.id, node.id);
      setMsg(aiCount > 0 ? `🗑 已删除 1 组对话（${ids.length} 条）` : "🗑 已删除 1 条消息");
    } catch (e) {
      setMsg(reportError("删除消息", e, { silent: true }));
    }
  };


  const startEdit = (m: { id: number; content: string }) => {
    setEditingId(m.id);
    // 编辑框里不带协议行（〔态度:…〕/〔导演代价〕）：用户一改就会把它删掉，
    // 存回去不带标记是正常的 —— 判定与账都已经落库了
    setEditText(stripCostMarker(stripStanceMarker(m.content)));
  };
  const saveEdit = async () => {
    if (!currentStory || editingId == null) return;
    // 输入侧硬拦也要覆盖「改历史」这条路（2026-11-01）：原来先发一句正常的话、
    // 再编辑成脏话就能绕过去。只查「我」的消息 —— AI 那侧的显示已由渲染层掩码负责，
    // 不该妨碍用户修 AI 回复里的错别字。
    const editing = messages.find((m) => m.id === editingId);
    if (editing?.role === "user") {
      const hit = findSensitive(editText);
      if (hit) {
        setMsg(`🛡 这条消息里有辱骂词「${hit.word}」，已拦截 —— 请不要辱骂 AI 或角色`);
        return;
      }
    }
    try {
      await invoke("update_message", {
        storyId: String(currentStory.id),
        messageId: editingId,
        content: editText,
      });
      setMsg("✅ 已修改历史剧情（后续续写将基于修改后的内容）");
      cancelEdit();
      if (node) await loadTimelineAndMessages(currentStory.id, node.id);
    } catch (e) {
      setMsg(reportError("修改历史消息", e, { silent: true }));
    }
  };
  const addInterlude = async () => {
    if (!currentStory) return;
    try {
      const n = await invoke<{ id: number; date_label: string }>("create_interlude_node", {
        storyId: String(currentStory.id), branchId: currentBranchId,
      });
      setMsg(`🎭 已创建插曲：${n.date_label}`);
      await loadTimelineAndMessages(currentStory.id, n.id, currentBranchId);
    } catch (e) {
      setMsg(reportError("创建插曲", e, { silent: true }));
    }
  };
  /**
   * 「时间流逝」里插入事件（v3.5.7 补回入口）。
   *
   * 2026-10-24 撤「天数排」时，能点的那条"⏳ 时间流逝 · 第 N~M 天"分隔被一起删了 ——
   * 逻辑（`timeGaps` / `insertEventAtDay` / 弹窗 / 后端 `create_node_at_day`）全在，
   * 只是**没有入口**。这里把它放回「+ 下一天」旁边。
   *
   * 选哪段空档：
   *   1. 当前这天**落在某段空档里** → 就那段（最符合"我在第 4 天，想补第 4 天的事"）；
   *   2. 否则取**当前天之后的第一段**；
   *   3. 都没有 → 提示"没有空白期"（时间连续时不该给用户一个打不开的弹窗）。
   */
  const openGapInsert = () => {
    const gaps = timeGaps();
    if (gaps.length === 0) {
      setMsg("⚠ 这条线的时间是连续的，没有空白期 —— 直接用「+ 下一天」加新的一天");
      return;
    }
    const pick = pickGap(gaps, node ? dayNoOf(node) : 0);
    if (!pick) return;
    setGapPrompt({ from: pick.from + 1, to: pick.to - 1, day: String(pick.from + 1), title: "" });
  };

  const storyHeader = (
        <>
          {/* v3.5.4：**固定头部**（用户 2026-10-24 要求）——
              第一排：分支条 + 下一天 / 插入插曲；第二排：这条线的天数药丸（可左右滑动）。
              它固定在对话区上方；下面的日摘要与消息照常跟着页面滚动。 */}
          <div
            style={{
              background: T.win,
              paddingTop: 8,
              paddingBottom: 8,
              marginBottom: 10,
              borderBottom: `1px solid ${T.lineSoft}`,
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
                {branches.length > 0 && <span style={{ fontSize: 11, color: T.text3, marginRight: 2 }}>分支：</span>}
                {/* 主线永远是第一项（只有主线时不显示它，避免"只有一个选项"的噪音） */}
                {(branches.length > 0 ? [{ id: null as string | null, name: "主线", color: "#6B7280" }, ...branches] : []).map((b) => {
                  const active = currentBranchId === b.id;
                  return (
                    <button key={b.id ?? "main"} onClick={() => void switchBranch(b.id)}
                      title={b.id === null
                        ? "主线（branch_id IS NULL）"
                        : `${(b as BranchDto).note ? (b as BranchDto).note + "\n" : ""}分叉节点 id=${(b as BranchDto).fork_node_id} · 该分支 ${(b as BranchDto).node_count ?? 0} 个节点`}
                      style={{
                        display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12,
                        padding: "3px 10px", borderRadius: 12, cursor: "pointer", fontFamily: "inherit",
                        border: `1px solid ${active ? b.color : T.line}`,
                        background: active ? "rgba(255,255,255,.06)" : "transparent",
                        color: active ? T.text1 : T.text2,
                        fontWeight: active ? 650 : 400,
                        borderBottom: active ? `2px solid ${b.color}` : `1px solid ${active ? b.color : T.line}`,
                      }}>
                      <span style={{ width: 8, height: 8, borderRadius: 4, background: b.color, flexShrink: 0 }} />
                      {b.name}{b.id !== null && (b as BranchDto).node_count ? <span style={{ color: T.text3, fontSize: 10 }}>({(b as BranchDto).node_count})</span> : null}
                      {/* 改名 / 备注（第五批 ④）—— 同样不要触发"切换分支" */}
                      {b.id !== null && (
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            const bd = b as BranchDto;
                            setBranchEdit({ id: bd.id, name: bd.name, note: bd.note ?? "", busy: false });
                          }}
                          title={`改名 / 写备注「${b.name}」`}
                          style={{ marginLeft: 2, padding: "0 5px", borderRadius: 6, border: "none",
                            background: "transparent", color: T.text3, fontSize: 12, lineHeight: 1,
                            cursor: "pointer", fontFamily: "inherit" }}>
                          ✏
                        </button>
                      )}
                      {/* 删除分支（主线不可删）—— 点它不要触发"切换分支" */}
                      {b.id !== null && (
                        <button className="btn-press"
                          onClick={(e) => { e.stopPropagation(); void removeBranch(b as BranchDto); }}
                          title={`删除分支「${b.name}」（只删它自己的节点，共享历史与主线不受影响）`}
                          style={{ marginLeft: 2, padding: "0 5px", borderRadius: 6, border: "none",
                            background: "transparent", color: T.text3, fontSize: 12, lineHeight: 1,
                            cursor: "pointer", fontFamily: "inherit" }}>
                          🗑
                        </button>
                      )}
                    </button>
                  );
                })}
                <button onClick={() => openBranchDialog()}
                  title="从某个节点分叉出一条新的故事线（会复制当前世界状态）"
                  style={{ marginLeft: branches.length > 0 ? 4 : 0, fontSize: 12, padding: "3px 12px", borderRadius: 12,
                    cursor: "pointer", fontFamily: "inherit", border: `1px dashed ${T.accent}`,
                    background: "transparent", color: T.accent }}>
                  ＋ 新建分支
                </button>
              <div style={{ flex: 1 }} />
              <button onClick={addNextDay} style={{ padding: "3px 12px", fontSize: 12, borderRadius: 14, border: `1px dashed ${T.text3}`, background: "transparent", color: T.text2, cursor: "pointer", fontFamily: "inherit" }}>+ 下一天</button>
              <button
                onClick={openGapInsert}
                title="在这条线没有剧情的空白期里新建一天（比如第 4~6 天没写，就在中间补一天）"
                style={{ padding: "3px 12px", fontSize: 12, borderRadius: 14, border: `1px dashed ${T.text3}`, background: "transparent", color: T.text2, cursor: "pointer", fontFamily: "inherit" }}
              >
                <Icon name="hourglass" size={13} /> 插入事件
              </button>
              <button onClick={addInterlude} style={{ padding: "3px 12px", fontSize: 12, borderRadius: 14, border: `1px dashed ${T.danger}`, background: "transparent", color: "#c98a80", cursor: "pointer", fontFamily: "inherit" }}><Icon name="film" size={13} /> 插入插曲</button>
              {/* v3.5.7：删除**当前这一天**（旧「天数排」每颗药丸上的 × 撤掉后，
                  删除入口就没了）。放这里是因为：目标唯一、位置固定、不会误点；
                  想删任意一天 → 右键药丸。 */}
              {node && (
                <button className="btn-press"
                  onClick={() => void removeNode(node.id, node.date_label)}
                  title={`删除「${node.date_label}」及其全部消息（删中间一天时，后面的天会自动接回去）`}
                  style={{ padding: "3px 12px", fontSize: 12, borderRadius: 14, border: `1px dashed ${T.danger}`,
                    background: "transparent", color: T.danger, cursor: "pointer", fontFamily: "inherit" }}
                >
                  🗑 删除第 {dayNoOf(node)} 天
                </button>
              )}
            </div>
            <DayStrip
              nodes={timelineNodes}
              branches={branches}
              currentBranchId={currentBranchId}
              currentNodeId={node?.id ?? null}
              onPick={(id) => { if (currentStory) void loadTimelineAndMessages(currentStory.id, id); }}
              // 右键药丸 → 删那一天（旧「天数排」的 × 的能力，收进右键以免误点）
              onDelete={(id, label) => void removeNode(id, label)}
            />
          </div>
        </>
  );

  return (
      (
        <>
          {/* v3.5.5：头部内容改为 portal 到滚动容器外面（见 App 的 storyHeaderSlot） */}
          {headerEl ? createPortal(storyHeader, headerEl) : null}

          <div style={{ display: "flex", flexDirection: "column", gap: 18, minHeight: 200 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10, color: T.text3, fontSize: 11 }}>
              <span style={{ flex: 1, height: 1, background: T.lineSoft }} />
              {node ? node.date_label : "—"} · {messages.length} 条消息
              <span style={{ flex: 1, height: 1, background: T.lineSoft }} />
            </div>
            {/* D 子项：当前这天的日摘要（生成一次即固化；没有就提示可生成） */}
            {(() => {
              const cur = timelineNodes.find((n) => n.id === node?.id);
              if (!cur) return null;
              return (
                <div style={{ border: `1px ${cur.day_summary ? "solid" : "dashed"} ${cur.day_summary ? T.okLine : T.lineSoft}`, borderRadius: 10, background: cur.day_summary ? "rgba(55,201,120,.05)" : "transparent", padding: "10px 14px" }}>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 11.5, color: cur.day_summary ? T.ok : T.text3, marginBottom: cur.day_summary ? 6 : 0, flexWrap: "wrap" }}>
                    <b><Icon name="list" size={12} /> 日摘要（这天发生了什么）</b>
                    {cur.day_summary
                      ? <span style={{ color: T.text3, fontWeight: 400 }}>已固化，不会自动回改；点右侧可覆盖</span>
                      : <span style={{ fontWeight: 400 }}>还没生成 —— 翻篇后会自动补；跨天回读时更早的日子只带摘要</span>}
                    <button
                      onClick={async () => {
                        if (cur.day_summary) {
                          const ok = await confirm({
                            title: "覆盖日摘要",
                            body: "这天已有日摘要，重新生成会覆盖它。\n\n摘要一旦生成就不再回改，覆盖后与历史对话的一致性由你把握。",
                            okText: "覆盖",
                            danger: true,
                          });
                          if (!ok) return;
                          makeDaySummary(true);
                        } else makeDaySummary(false);
                      }}
                      style={{ marginLeft: "auto", padding: "2px 10px", fontSize: 11, borderRadius: 7, border: `1px solid ${T.ok}`, background: T.okSoft, color: T.ok, cursor: "pointer" }}
                    >{cur.day_summary ? "重新生成" : <><Icon name="list" size={12} /> 生成日摘要</>}</button>
                  </div>
                  {cur.day_summary && <div style={{ fontSize: 12, color: T.text2, lineHeight: 1.75 }}>{cur.day_summary}</div>}
                </div>
              );
            })()}
            {messages.length === 0 && (
              <p style={{ color: T.text3, fontSize: 13 }}>这一天还没有剧情。在下面输入开始。</p>
            )}
            {messages.map((m, mi) => (
              <div key={m.id} id={`msg-${m.id}`} style={{ display: "flex", gap: 10, maxWidth: "78%", width: editingId === m.id ? "60%" : undefined, alignSelf: m.role === "user" ? "flex-end" : "flex-start", flexDirection: m.role === "user" ? "row-reverse" : "row" }}>
                <div style={{ width: 30, height: 30, flex: "0 0 30px", borderRadius: 9, marginTop: 2, display: "flex", alignItems: "center", justifyContent: "center", fontSize: 11, fontWeight: 600, background: m.role === "user" ? `linear-gradient(135deg,${T.info},${T.purple})` : "linear-gradient(135deg,#FF7A18,#ffc078)", color: m.role === "user" ? "#fff" : T.onAccent }}>
                  {m.role === "user" ? "我" : "✦"}
                </div>
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div style={{ fontSize: 11, color: T.text3, marginBottom: 5, display: "flex", gap: 8, alignItems: "center", justifyContent: m.role === "user" ? "flex-end" : "flex-start" }}>
                    <span style={{ color: T.text2, fontWeight: 600 }}>{m.role === "user" ? "我" : "导演模式"}</span>
                    <span>{m.created_at}</span>
                    {/* 时段标记（2026-10-29）：只在**变档**时显示一次（早→午 才出现「午」） */}
                    {m.tod && m.tod !== (messages[mi - 1]?.tod ?? "") && (
                      <span title="这一轮的时段（日结判作息用）"
                        style={{ padding: "0 6px", borderRadius: 6, border: `1px solid ${T.line}`, color: T.text2, fontSize: 10 }}>
                        {m.tod}
                      </span>
                    )}
                    {editingId !== m.id && (
                      <button onClick={() => startEdit(m)} style={{ fontSize: 11, background: "none", border: "none", color: T.text3, cursor: "pointer", padding: 0 }}><Icon name="pencil" size={12} /> 编辑</button>
                    )}
                      {/* 删除：只在「我」的消息上给入口，按"我 + 紧随的 AI 回复"成组删 */}
                      {m.role === "user" && editingId !== m.id && (
                        <button className="btn-press" onClick={() => void deletePair(m)} title="删除这一组（我的消息 + 后面的 AI 回复）"
                          style={{ fontSize: 11, background: "none", border: "none", color: T.text3, cursor: "pointer", padding: 0 }}>🗑 删除这组</button>
                      )}
                  </div>
                  {editingId === m.id ? (
                    <div>
                      <textarea value={editText} onChange={(e) => setEditText(e.target.value)} ref={editRef} rows={1} style={{ width: "100%", boxSizing: "border-box", minHeight: 34, maxHeight: "40vh", padding: "6px 8px", fontSize: 13, lineHeight: 1.6, fontFamily: "inherit", borderRadius: 6, border: `1px solid ${T.line}`, background: T.fill, color: T.text1, resize: "none", overflowY: "auto", outline: "none" }} />
                      <div style={{ marginTop: 6, display: "flex", gap: 8 }}>
                        <button onClick={saveEdit} style={{ fontSize: 12, padding: "3px 10px", cursor: "pointer", border: `1px solid ${T.line}`, background: T.fill, color: T.text2, borderRadius: 6 }}>保存</button>
                        <button onClick={cancelEdit} style={{ fontSize: 12, padding: "3px 10px", cursor: "pointer", border: `1px solid ${T.line}`, background: T.fill, color: T.text2, borderRadius: 6 }}>取消</button>
                      </div>
                    </div>
                  ) : (
                    <>
                      {/* 导演指令：独立小条显示在气泡上方，正文里不重复出现 */}
                      {m.role === "user" && parseDirector(m.content) && (
                        <div style={{ marginBottom: 5, padding: "5px 11px", borderRadius: 9, border: `1px dashed rgba(255,122,24,.45)`, background: T.accentSoft, color: T.accent, fontSize: 11, lineHeight: 1.6, whiteSpace: "pre-wrap", textAlign: "left" }}>
                          🎬 导演指令：{parseDirector(m.content)}
                        </div>
                      )}
                      {(m.role !== "user" || stripDirector(m.content)) && (
                    <div style={{ padding: "11px 14px", borderRadius: 14, fontSize: 13.5, lineHeight: 1.75, wordBreak: "break-word", position: "relative", background: m.role === "user" ? "linear-gradient(135deg,#3573ee,#2b5fd0)" : T.aiBubble, border: m.role === "user" ? "none" : `1px solid ${T.lineSoft}`, borderTopLeftRadius: m.role === "user" ? 14 : 5, borderTopRightRadius: m.role === "user" ? 5 : 14, color: m.role === "user" ? "#fff" : "#dfe3ec", boxShadow: m.role === "user" ? "0 4px 14px rgba(47,111,235,.24)" : "none" }}>
                      {m.role === "user" ? (
                      <span style={{ whiteSpace: "pre-wrap" }}>{stripDirector(cleanBody(m.content))}</span>
                    ) : (
                      <div>
                        {parseScriptBlocks(cleanBody(m.content), chars.map((cc) => cc.name)).map((b, bi) =>
                          b.type === "speaker" ? (
                            <div key={bi} style={{ fontSize: 12, fontWeight: 700, color: T.accent, margin: "10px 0 2px", letterSpacing: 1 }}>{b.text}</div>
                          ) : b.type === "narr" ? (
                            <div key={bi} style={{ color: "#9aa3b2", lineHeight: 1.8, marginBottom: 8 }}>{b.text}</div>
                          ) : b.type === "action" ? (
                            <div key={bi} style={{ color: "#8a91a1", fontStyle: "italic", lineHeight: 1.8, marginBottom: 8 }}>{b.text}</div>
                          ) : b.type === "inner" ? (
                            /* 沉浸式心声（角色内心原声）：斜体 + 暖玫瑰色 + 左侧竖线，与旁白/动作区分 */
                            <div key={bi} style={{ color: "#d9a7bd", fontStyle: "italic", lineHeight: 1.8, marginBottom: 8, paddingLeft: 10, borderLeft: "2px solid rgba(217,167,189,.45)" }}>{b.text}</div>
                          ) : (
                            <div key={bi} style={{ marginBottom: 8, lineHeight: 1.8 }}>
                              <span style={{ display: "inline-block", fontSize: 11, fontWeight: 600, color: T.accent, background: T.accentSoft, padding: "1px 8px", borderRadius: 9, marginRight: 8, verticalAlign: 1 }}>{b.name}</span>
                              <span style={{ color: "#dfe3ec" }}>{b.text}</span>
                            </div>
                          )
                        )}
                      </div>
                    )}
                      {failureOf(m.content) && (
                        <div style={{ marginTop: 8, fontSize: 11.5, lineHeight: 1.7, color: T.danger }}>
                          ⚠ 失败原因：{failureOf(m.content)}
                        </div>
                      )}
                      {m.id < 0 && (
                        <span style={{ display: "inline-block", width: 7, height: 15, background: T.accent, verticalAlign: -2, marginLeft: 2, animation: "dsh-blink 1s steps(2) infinite", borderRadius: 1 }} />
                      )}
                    </div>
                      )}
                      {/* 赦免请求（2026-10-27）：挂在 AI 回复下面的盒子，不进剧情历史。
                          五段按用户定的顺序排；她的回答只显示最后一句（同意/不同意）。 */}
                      {m.role !== "user" && pardons.filter((pd) => pd.message_id === m.id).map((pd) => {
                        const vText = pd.verdict === "agreed" ? "同意，可以点「确认赦免」了"
                          : pd.verdict === "refused" ? "不同意"
                          : pd.verdict === "unclear" ? "没看懂她的回答（可再问一次）"
                          : "等待回答";
                        const vColor = pd.verdict === "agreed" ? T.ok : pd.verdict === "refused" ? T.danger : T.text3;
                        return (
                          (() => {
                            const myN = pd.my_name || "用户";
                            const aiN = pd.ai_name || "她";
                            const dir = pd.director || "（未记录）";
                            const add = pd.extra || "（无）";
                            return (
                              <div key={pd.id} style={{ marginTop: 6, border: `1px dashed ${T.line}`, borderRadius: 10, background: "#15181e", padding: "8px 11px", fontSize: 11.5, lineHeight: 1.75, color: T.text2 }}>
                                <div>📨 用户：{myN} 请求赦免刚刚那笔「{pd.kind || "导演"}」代价</div>
                                <div>当时「{myN}」对你使用的导演指令是「{dir}」，注意这里是当时的情况，不是现在，现在同意与否在于你是否真的同意</div>
                                <div>这是单独的模块判断：判断你是否原谅刚刚那条导演指令（以及你为它付的代价）</div>
                                <div>回复模板：〔赦免:同意〕 / 〔赦免:不同意〕</div>
                                <div>同意代表你原谅刚刚的指令，不同意代表不原谅。「{myN}」想要补充的是：「{add}」</div>
                                <div>「{aiN}」理由是：______</div>
                                <div>「{aiN}」想对「{myN}」说：_____（可以不说）</div>
                                <div style={{ marginTop: 4, color: vColor, whiteSpace: "pre-wrap" }}>💬 她的回答：{(() => {
                                  // 她的回复可能把〔赦免:…〕写在最前面（模型常这么干）——
                                  // 显示时把标记挪到最后，读起来才是"理由 → 想说的话 → 判定"。
                                  const lines = pd.reply.split("\n").map((x) => x.trim()).filter(Boolean);
                                  const marks = lines.filter((l) => l.startsWith("〔赦免"));
                                  const rest = lines.filter((l) => !l.startsWith("〔赦免"));
                                  return [...rest, ...marks].join("\n") || "（空）";
                                })()}（{vText}）</div>
                              </div>
                            );
                          })()
                        );
                      })}
                    </>
                  )}
                </div>
              </div>
            ))}
          </div>

        </>
      )
  );
}
