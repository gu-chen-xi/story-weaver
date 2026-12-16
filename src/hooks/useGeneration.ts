// 生成流（C1，2026-10-18）：从 `views/StoryInput.tsx` 抽出来的"发消息 / 停生成 / 流式事件"。
//
// 为什么抽：
//   * StoryInput 很长、props 很多，其中一半逻辑都是这一条链路（存用户消息 → 监听流式事件 →
//     调流式 API → 收尾刷新 + 补摘要 + 演进分析）；
//   * 视图和链路混在一起，任何一处改动都要在大段 JSX 里找；
//   * 抽成 hook 后，StoryInput 只剩"渲染 + 本页小菜单状态"，链路可以单独读、单独改。
//
// **行为完全不变**：本文件里的代码是从 StoryInput 里**逐字搬来的**，只把外部依赖改成 `deps.xxx`。
// 五批修复的坑都还在（见下面各处注释）：连点并发、requestId 过滤、孤儿用户消息撤销、
// 监听器卸载清理、失败回填输入框。
//
// 依赖注入而不是自己取 state：这个链路要读写 App/会话层的十几个东西（消息、节点、角色、开关…），
// 自己再取一遍会变成两份状态源。调用方（StoryInput）把它们原样传进来即可。

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Dispatch, SetStateAction } from "react";
import { useEffect } from "react";
import { DIRECTOR_TAG } from "../constants";
import { expectedError, reportError } from "../lib/errors";
import { findSensitive, sanitizeStream } from "../lib/sensitive";
import { nowStamp } from "../lib/time";
import type { Story } from "../types";
import { phoneSender, type PhoneForward } from "./useMobileBridge";

export type GenMode = "旁白" | "对话";

export type GenMessage = {
  id: number;
  role: string;
  content: string;
  mode: string;
  created_at: string;
};

/// 这个链路需要外部提供的一切（全部来自 App / useStorySession / StoryInput 的 props）
export type UseGenerationDeps = {
  currentStory: Story | null;
  node: { id: number; date_label: string } | null;

  /// 输入框内容与写回（失败时要把文字还给用户）
  input: string;
  setInput: Dispatch<SetStateAction<string>>;

  setMsg: Dispatch<SetStateAction<string>>;

  navMode: GenMode;
  /// 待发导演指令（一次性）
  directors: string[];
  /// 导演指令被软件锁住（AI 扮演者 → 用户扮演者 强度 = 0）：
  /// 已排队但没发出去的也**不发**（判定见 lib/directorGate.ts）
  directorBlocked: boolean;
  updateDirectors: (list: string[]) => void;

  sensitiveFilter: boolean;
  myRole: string;
  aiRole: string;
  constraints: string[];
  lenLevel: "简单" | "详细";
  memoryCtx: boolean;
  recallPick: number[];

  /// 本次请求 id（用于"正在生成中"的互斥判断）
  genRequestRef: { current: string | null };
  setGenRequestId: Dispatch<SetStateAction<string | null>>;
  /// 卸载时注销监听的清理函数
  activeCleanupRef: { current: (() => void) | null };

  setMessages: Dispatch<SetStateAction<GenMessage[]>>;
  loadTimelineAndMessages: (storyId: number, nodeId?: number, branchOverride?: string | null) => Promise<void>;
  loadChars: (storyId: number) => Promise<void>;
  loadDebug: () => Promise<void>;
  loadProposals: () => Promise<void>;
  backfillSummaries: (storyId: string, currentNodeId: number) => Promise<void>;
  autoSummarizeToday: (storyId: string, nodeId: number) => Promise<void>;
  autoAnalyze: boolean;
  /// v3.4：导演监视器「当前角色卡」上的焦点角色名。
  /// 用途：示例对话的第③优先级（①@提到 ②AI扮演 ③它 ④不给）。
  panelFocusName: string;
  /// 导演代价账本（2026-10-27）：每轮生成后后端会结一笔账，这里喊一声让它重拉
  reloadDirectorCosts: () => Promise<void>;
  /// 时段标记（2026-10-29）：早/午/晚，随用户消息存进 messages.meta（不写正文）
  tod: string;
};

export type UseGenerationResult = {
  sendMessage: () => Promise<void>;
  stopGeneration: () => Promise<void>;
};

export function useGeneration(deps: UseGenerationDeps): UseGenerationResult {
  const {
    currentStory, node, input, setInput, setMsg, navMode, directors, directorBlocked, updateDirectors,
    sensitiveFilter, myRole, aiRole, constraints, lenLevel, memoryCtx, recallPick,
    genRequestRef, setGenRequestId, activeCleanupRef, setMessages,
    loadTimelineAndMessages, loadChars, loadDebug, loadProposals,
    backfillSummaries, autoSummarizeToday, autoAnalyze, panelFocusName,
    reloadDirectorCosts, tod,
  } = deps;

  /** 桌面这次**没接**手机那条请求时：把理由推回手机（手机端能看见原因），并放掉总线登记。
   *  不发理由的话手机上只能收到一个没有原因的 `cancel`，用户看到的就是"消息发出去又没了"。 */
  const rejectForwarded = async (requestId: string | undefined, reason: string) => {
    if (!requestId) return;
    try {
      await invoke<boolean>("mobile_reject", { requestId, reason });
    } catch (e) {
      expectedError("把拒绝理由送回手机失败（后端 20 秒兜底还会再收一次）", e);
    }
  };

  /** 等桌面这次收尾（最多等 2 秒）。
   *  2026-12-15 起不再"手机赢"：正常路径上桌面在生成时手机发送会被 gen_bus 直接拒（409），
   *  这里只是竞态兜底（手机已登记、桌面的收尾还没 return 的窗口），等它退干净再接着走。 */
  const waitDesktopIdle = async (ms = 2000) => {
    const until = Date.now() + ms;
    while (genRequestRef.current && Date.now() < until) {
      await new Promise((r) => setTimeout(r, 50));
    }
  };

  const sendMessage = async (overrideText?: string, fwd?: PhoneForward) => {
    // 两个 override 都是手机端递过来的（那边没有 input state，也**没有**自己的 requestId）
    const forwarded = !!fwd?.requestId;
    // 2026-12-15（E-UI-46）：`onClick={sendMessage}` 会把 React 的点击事件当成 overrideText 传进来
    // → `event.trim is not a function`，➤ 发送按钮点了没反应。这里只认真正的字符串。
    const rawText = (typeof overrideText === "string" ? overrideText : input).trim();
    if (!currentStory || !node || !rawText) {
      await rejectForwarded(fwd?.requestId, "电脑上没有打开故事 —— 先在电脑上打开这个故事再发");
      return;
    }

    // 手机看的是哪一天，生成就发在哪一天。
    // **同故事不同天**：让桌面跟着切过去（手机是遥控器，设计 §8.2）—— 不切的话回复会写进
    // 桌面当前那一天，手机上永远看不到（E-UI-39）。
    // **不同故事**：正常由 `useMobileBridge` 先把桌面切到手机那个故事（跨故事可发）；
    // 走到下面这个拒绝分支 = 桥没切成功（或调用方没走桥），把理由推回手机，别悄悄换掉桌面正在写的故事。
    let storyId = currentStory.id;
    let nodeId = node.id;
    if (forwarded && fwd?.storyId != null && fwd.nodeId != null) {
      const wantStory = Number(fwd.storyId);
      if (wantStory !== storyId) {
        await rejectForwarded(fwd.requestId, "电脑上打开的是另一个故事 —— 先在手机上切到电脑正在写的那个故事");
        setMsg("📱 手机发来消息，但它看的是另一个故事（已拒收，理由已发回手机）");
        return;
      }
      if (fwd.nodeId !== nodeId) {
        await loadTimelineAndMessages(wantStory, fwd.nodeId, null);
        nodeId = fwd.nodeId;
      }
    }
    // **正在生成中不允许再发**（《现状说明》5.3：连点两次会并发两条流 → 正文串行/重复）
    if (genRequestRef.current) {
      if (!forwarded) { setMsg("⚠ 正在生成中，请等它结束，或点「⏹ 停止」"); return; }
      // 2026-12-15 起不再"手机赢"：规则是"任何一边在生成，另一边只能先停"。
      // 手机发送在 gen_bus 那层就被拒了，能走到这里只剩竞态窗口 —— 等桌面这次收尾，
      // 不然两条的 finally / 撤回逻辑会互相踩。
      await waitDesktopIdle();
    }
    const text = rawText;
    // 输入侧**硬拦**（2026-11-01 用户定：不允许辱骂 AI 或角色）。
    // 匹配走 lib/sensitive 的归一化版本 → "傻b""傻 逼""ＣＮＭ" 这类变体也拦得住。
    if (sensitiveFilter) {
      const hit = findSensitive(text);
      if (hit) {
        setMsg(`🛡 这条消息里有辱骂词「${hit.word}」，已拦截 —— 请不要辱骂 AI 或角色`);
        await rejectForwarded(fwd?.requestId, `这条消息里有辱骂词「${hit.word}」，已拦截`);
        return;
      }
    }
    // 导演指令：仅沉浸对话模式，一次性——附加到本条消息开头，发完清空。
    // v3.7.0：强度闸门锁住时**已排队的也不发**（不然闸门形同虚设：
    // 用户可能先排队、再去改关系，队列会一直留着）。
    const pendingDirectors =
      navMode === "对话" && !directorBlocked ? directors.filter((d) => d.trim()) : [];
    if (!text && pendingDirectors.length === 0) return;
    // 解析 #标签（元指令，从剧情正文中剥离）与 @角色（本次聚焦，仅注入提示词）
    const tagRe = /#([^\s#，。、！？]+)/g;
    const tags = (text.match(tagRe) || []).map((t) => t.slice(1)).join(",");
    const stripped = tags ? text.replace(tagRe, "").replace(/\s+/g, " ").trim() : text;
    const focus = text.match(/@([^\s@，。、！？]+)/)?.[1] || "";
    // 指令在正文之前，用空行分隔（后端按同一前缀解析并剥离）
    // 手机发来的话**不挂桌面排着的导演指令**，也不清桌面的输入框草稿 ——
    // 那些都是桌面用户正在用的东西，被手机顺手用掉/清掉会很莫名其妙。
    const content = !forwarded && pendingDirectors.length > 0
      ? `${DIRECTOR_TAG}${pendingDirectors.join("\n")}${stripped ? "\n\n" + stripped : ""}`
      : stripped;
    if (!forwarded) {
      setInput("");
      if (pendingDirectors.length > 0) updateDirectors([]);   // 一次性：发完即清空待发列表
    }

    // 声明在 try 之外：catch / finally 里要用它（finally 只清"自己这条"的状态）
    let userMsgId: number | undefined;
    let requestId: string | null = null;
    try {
      // 存用户消息（**记下 id**：请求失败时要把这条"孤儿用户消息"撤掉，
      // 否则重发会在历史里留下两份一样的输入 —— 用户实测反馈）
      userMsgId = await invoke<number>("create_message", {
        storyId: String(storyId),
        nodeId: nodeId,
        role: "user",
        content,
        mode: navMode === "旁白" ? "narr" : "chat", // 用户消息记录发送时模式，导出按模式过滤
        tod, // 时段标记（早/午/晚）：存 meta，日结判作息用
        // 2026-11-10：这一轮谁在演谁 —— 写进 meta，供「角色视角」提示词装配器取料
        aiRole,
        myRole,
      });
      await loadTimelineAndMessages(storyId, nodeId);

      // 准备一个空的 AI 气泡，逐字追加
      const placeholderId = -Date.now();
      setMessages((prev) => [...prev, {
        id: placeholderId,
        node_id: nodeId,
        role: "assistant",
        content: "",
        mode: "chat",
        created_at: nowStamp(),
      }]);

      // 第五批：本次请求的唯一 id（后端用它做取消登记）
      // `randomUUID` 在部分 WebView / 非安全上下文里不存在 —— 用**带类型的可选读取**
      // 而不是 `as any`（后者会让整个表达式的类型检查失效）
      const webCrypto = globalThis.crypto as (Crypto & { randomUUID?: () => string }) | undefined;
      // 手机转发：**必须沿用手机 POST 拿到的那个 id**。手机页的 SSE 匹配、停止按钮都对着它；
      // 桌面这边再造一个新的 → `gen_bus` 的 `is_mine` 判不过，手机收不到任何 delta/done，
      // 而且总线状态永远卡着（E-UI-38，2026-12-05）。
      requestId = fwd?.requestId
        ?? (typeof webCrypto?.randomUUID === "function"
          ? webCrypto.randomUUID()
          : `req-${Date.now()}-${Math.random().toString(16).slice(2)}`);
      genRequestRef.current = requestId;
      setGenRequestId(requestId);

      // 监听流式事件
      // 第五批（《现状说明》5.3）：**事件带 requestId，只认自己那次**。
      // 原来的事件是全局广播、不带请求编号 —— 多窗口 / 旧监听器残留 / 连发两次时，
      // 同一批增量会被多个气泡同时追加，表现为"正文重复 / 串行"。
      const isMine = (p: { requestId?: string }) => !p.requestId || p.requestId === requestId;
      // 输出侧过滤的**按需扣留**：中文流式常按字切，'傻' 和 '逼' 落在两个 delta 里时
      // 单独替换谁都匹配不上 —— 所以**末尾正好是某个敏感词的开头**时，先把那几个字扣住。
      // 2026-11-29：从"固定扣最后 8 个字"改成这样，正常文字第一个字立刻下发（首字延迟显著下降）。
      let streamCarry = "";
      const unlistenToken = await listen<{ requestId?: string; delta: string }>("chat-token", (e) => {
        if (!isMine(e.payload)) return;   // 不是本次请求的增量 → 忽略
        let delta = e.payload.delta;
        if (sensitiveFilter) {
          const r = sanitizeStream(streamCarry, delta);
          streamCarry = r.carry;
          delta = r.out;
          if (!delta) return;             // 尾巴还没到能安全切开的长度 → 这一轮不下发
        }
        setMessages((prev) => prev.map((m) =>
          m.id === placeholderId ? { ...m, content: m.content + delta } : m
        ));
      });
      // 导演代价自动扣关系（2026-10-27）：后端记完账顺手改了 relations.strength，
      // 这里接一条事件把"扣了多少"说给用户听（T3 剧情区浮层，不用去账本里找）。
      const unlistenDirectorCost = await listen<{
        requestId?: string; kind: string; from: string; to: string;
        old: number; new: number; delta: number;
      }>("director-cost", (e) => {
        if (!isMine(e.payload)) return;
        const p2 = e.payload;
        const floor = p2.new === 0 ? "，已到底" : "";
        setMsg(`🎬 导演代价（${p2.kind}）：${p2.from} → ${p2.to} 关系强度 ${p2.old} → ${p2.new}（已自动下降 ${p2.delta}${floor}）`);
      });
      // 三维数值自动变化（2026-10-29）：插件开着时后端会改 characters 并回传这一轮的改动。
      // 只做一件事：把「谁 / 哪项 / 变了多少 / 因为什么」说给用户听（不弹确认，改完可撤销）。
      const unlistenStatChange = await listen<{
        requestId?: string; character: string; day?: string;
        changes: { dim: string; old: number; new: number; delta: number; kind: string }[];
      }>("stat-change", (e) => {
        if (!isMine(e.payload)) return;
        const DIM: Record<string, string> = { stamina: "体力", sanity: "理智", screen: "存在感" };
        const lines = e.payload.changes.map((c) => `${DIM[c.dim] ?? c.dim} ${c.delta > 0 ? "+" : ""}${c.delta} → ${c.new}（${c.kind}）`);
        if (lines.length) {
          const day = e.payload.day ? `（${e.payload.day}）` : "";
          setMsg(`🌱 ${e.payload.character}：${lines.join(" · ")}${day}`);
        }
      });
      const unlistenDone = await listen<{ requestId?: string }>("chat-done", async (e) => {
        if (!isMine(e.payload)) return;   // 别的请求的结束事件 → 不理它
        finishListeners();
        await loadTimelineAndMessages(storyId, nodeId);
        await loadChars(storyId); // M5: 回复后刷新角色状态卡
        await loadDebug(); // 刷新当前节点的 Token 预算（基于请求记录）
        // 导演代价：后端在存回复时已结账（见 director.rs），这里把新账拉回来
        void reloadDirectorCosts();
        // D 子项：回复完成后 ① 补齐更早那些天 ② 当天到量则自动刷当天摘要（都不阻塞界面）
        backfillSummaries(String(storyId), nodeId).then(() =>
          autoSummarizeToday(String(storyId), nodeId)
        );
        // 第三批：回复后**静默**跑一次演进分析（纯本地规则、不调 API；失败不影响写作）
        if (autoAnalyze) {
          invoke<[number, number]>("auto_analyze_evolution", { storyId: String(storyId), nodeId })
            .then(async ([nProposals, nApplied]) => {
              if (nProposals > 0 || nApplied > 0) {
                setMsg(`📋 演进分析：新增提案 ${nProposals} 条${nApplied > 0 ? `，自动应用 ${nApplied} 组` : ""}（见「演进提案」）`);
                await loadProposals();
              }
            })
            .catch((e) => expectedError("自动演进分析失败，不影响写作", e));
        }
      });
      // 收尾共用：注销四个监听器 + 从库里重新读（这样"部分生成"的标记也能显示出来）
      const finishListeners = () => {
        // 收尾：把扣住的尾巴吐出来（否则回复最后那几个"疑似词首"的字会一直"没写完"）
        if (sensitiveFilter && streamCarry) {
          const tail = sanitizeStream(streamCarry, "", true);
          streamCarry = "";
          if (tail.out) {
            setMessages((prev) => prev.map((m) =>
              m.id === placeholderId ? { ...m, content: m.content + tail.out } : m
            ));
          }
        }
        unlistenToken();
        unlistenDirectorCost();
        unlistenStatChange();
        unlistenDone();
        unlistenError();
        unlistenCancelled();
        if (genRequestRef.current === requestId) {
          genRequestRef.current = null;
          setGenRequestId(null);
        }
      };
      // **停止**（第五批新增）：后端把已生成的部分存下来并标记，这里重读显示
      const unlistenCancelled = await listen<{ requestId?: string; detail: string }>("chat-cancelled", async (e) => {
        if (!isMine(e.payload)) return;
        finishListeners();
        await loadTimelineAndMessages(storyId, nodeId);
        setMsg("⏹ 已停止生成 —— 已生成的部分保留在消息里（带未完成标记）");
        console.debug("[生成已停止]", e.payload.detail);
      });
      const unlistenError = await listen<{ requestId?: string; detail: string; partial?: string }>("chat-error", async (e) => {
        if (!isMine(e.payload)) return;
        const hadPartial = !!e.payload.partial;
        finishListeners();
        if (hadPartial) {
          // 已经收到一部分 → 后端把它存下来了（带"未完成"标记），重读并提示
          await loadTimelineAndMessages(storyId, nodeId);
          setMsg("⚠ 生成中断（已保留收到的部分）：" + e.payload.detail);
        } else {
          setMessages((prev) => prev.filter((m) => m.id !== placeholderId));
          setMsg("❌ " + e.payload.detail);
        }
      });

      // 第五批（《现状说明》5.3）：**把清理登记到 ref，组件卸载时也能注销**。
      // 原实现只在 done/error 里注销；用户在生成中切走页面/关故事时监听器会留到进程结束。
      activeCleanupRef.current = finishListeners;

      // 调流式 API
      await invoke("generate_story_reply_stream", {
        storyId: String(storyId),
        nodeId: nodeId,
        userText: content,
        mode: navMode === "旁白" ? "narr" : "chat",
        myRole,
        aiRole,
        focusRole: focus,
        // v3.4：示例对话第③优先级（导演监视器焦点角色）；空串也让后端按"没有"处理
        exampleOwner: panelFocusName || null,
        tags,
        constraints: constraints.map((cst, i) => `${i + 1}. ${cst}`).join("\n"),
        lengthLevel: lenLevel,
        memory: memoryCtx,
        recallDays: recallPick.length ? recallPick : null,
        requestId,
      });
    } catch (e) {
      // **失败要撤销这条用户消息并把文字还给输入框**（用户实测反馈）：
      // 存用户消息发生在调 API **之前**，请求失败后那条消息会留在历史里成为"孤儿"，
      // 用户重发就会看到两份一样的输入。
      // 用消息 id 精确删除（不靠文本匹配），并把文字放回输入框，避免还要重打。
      let rolledBack = userMsgId == null;
      try {
        if (userMsgId != null) {
          await invoke("delete_message", { storyId: String(storyId), messageId: userMsgId });
          await loadTimelineAndMessages(storyId, nodeId);
          rolledBack = true;
        }
      } catch (e2) {
        reportError("撤回未发送的用户消息", e2, { silent: true });
      }
      // 手机发来的话**不进桌面输入框** —— 那会盖掉用户正在打的字
      if (!forwarded) setInput(stripped);
      const why = String(e);
      setMsg(forwarded
        ? (rolledBack ? `❌ 发送失败（已撤回这条消息）: ${why}` : `❌ 发送失败（撤回历史消息失败，请手动删掉那条）: ${why}`)
        : (rolledBack
          ? "❌ 发送失败（已撤回这条消息，文字已放回输入框，可直接重发）: " + why
          : "❌ 发送失败（文字已放回输入框，但撤回历史消息失败，请检查后手动删除）: " + why));
    } finally {
      // **只清"自己这条"**：手机插进来接管之后，别把它的状态清掉（E-UI-38）
      if (requestId && genRequestRef.current === requestId) {
        genRequestRef.current = null;
        setGenRequestId(null);
      }
    }
  };

  const stopGeneration = async () => {
    const id = genRequestRef.current;
    if (!id) { setMsg("当前没有正在进行的生成"); return; }
    setMsg("⏹ 正在停止…");
    try {
      const found = await invoke<boolean>("cancel_generation", { requestId: id });
      if (!found) setMsg("⚠ 生成已经结束了");
    } catch (e) {
      setMsg(reportError("停止生成", e, { silent: true }));
    }
  };

  // 手机端递过来的消息（feat/ios-remote，2026-12-07 改成"登记交接"）。
  //
  // 监听**不在这里**：`useGeneration` 只在剧情页挂载，用户去「设置 → 手机连接」看配对码时
  // 这个组件根本没渲染 → 手机发来的消息没人接（E-UI-41 实测）。
  // 现在 `mobile-send` 由 App 层的 `useMobileBridge` 常驻监听，需要时先把桌面切到那个故事，
  // 再通过这里登记的函数把话交进来 —— 走的还是**整条现有链路**（敏感词、#标签、@聚焦、
  // 导演指令、生成、写库、关系分析），手机上发的话和桌面上发的话完全同一套逻辑。
  //
  // `requestId` 必须原样传下去：手机 POST 已经拿它登记了生成总线，手机的 SSE 和停止按钮
  // 都对着这个 id。漏传（或在这里另生成一个）→ 手机的流全丢 + 总线卡死（E-UI-38）。
  phoneSender.current = sendMessage;
  useEffect(() => () => {
    phoneSender.current = null;
  }, []);

  return { sendMessage, stopGeneration };
}
