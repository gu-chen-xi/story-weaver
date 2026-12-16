// 手机 → 桌面的交接桥（2026-12-07）。
//
// 为什么放在 App 这一层：`mobile-send` 的监听原来挂在 `useGeneration` 里，而它只在
// **剧情页**（`view === "story"`）挂载。用户去「设置 → 📱 手机连接」看配对码时，剧情页
// 根本没渲染 → 手机发来的消息**没人接**，等后端兜底超时就报「电脑上没接住这条消息」（当时 8 秒，现为 20 秒）。
// 实测踩到（E-UI-41）。
//
// 现在：App 层常驻监听 →
//   ① 电脑没打开那个故事就先切过去（手机是遥控器；剧情页挂上之后才有人生成）；
//   ② 等 `useGeneration` 把 `sendMessage` 登记进来；
//   ③ 交话给它（它内部还会把电脑切到手机看的那一天，见 E-UI-39）。

import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { expectedError } from "../lib/errors";
import type { Story } from "../types";

/** 一次手机转发的身份（= `mobile-send` 的 payload）。 */
export type PhoneForward = {
  text?: string;
  requestId?: string;
  storyId?: string | number;
  nodeId?: number;
};

type Sender = (text: string, fwd: PhoneForward) => Promise<void>;

/** `useGeneration` 挂载时把 `sendMessage` 登记在这里；App 层的监听通过它交接。 */
export const phoneSender: { current: Sender | null } = { current: null };

async function rejectPhone(requestId: string | undefined, reason: string) {
  if (!requestId) return;
  try {
    await invoke<boolean>("mobile_reject", { requestId, reason });
  } catch (e) {
    expectedError("把拒绝理由送回手机失败（后端 20 秒兜底还会再收一次）", e);
  }
}

/** 等 `useGeneration` 挂上（最多 `ms`）。返回 null = 一直没挂上。 */
function waitSender(ms: number): Promise<Sender | null> {
  const until = Date.now() + ms;
  return new Promise((resolve) => {
    const tick = () => {
      if (phoneSender.current) return resolve(phoneSender.current);
      if (Date.now() >= until) return resolve(null);
      setTimeout(tick, 100);
    };
    tick();
  });
}

/** 在故事列表里找 id；列表刚启动时可能还没拉回来，最多等 `ms`。 */
async function findStory(
  list: () => Story[],
  storyId: number,
  ms = 2000,
): Promise<Story | null> {
  const until = Date.now() + ms;
  for (;;) {
    const hit = list().find((s) => s.id === storyId);
    if (hit) return hit;
    if (Date.now() >= until) return null;
    await new Promise((r) => setTimeout(r, 100));
  }
}

export function useMobileBridge(deps: {
  stories: Story[];
  currentStory: Story | null;
  enterStory: (s: Story, view?: "timeline" | "story") => Promise<void>;
}) {
  const storiesRef = useRef(deps.stories);
  const currentRef = useRef(deps.currentStory);
  const enterRef = useRef(deps.enterStory);
  storiesRef.current = deps.stories;
  currentRef.current = deps.currentStory;
  enterRef.current = deps.enterStory;

  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;

    const handle = async (p: PhoneForward) => {
      const storyId = Number(p.storyId);
      // 列表可能还没拉回来（刚启动就发），等它一下再判"没有这个故事"
      const story = await findStory(() => storiesRef.current, storyId);
      if (!story) {
        await rejectPhone(p.requestId, "电脑上没有这个故事（可能已经删了）");
        return;
      }
      // 已经在同一个故事、剧情页也挂着 → 直接交话
      let sender: Sender | null = null;
      if (currentRef.current?.id === storyId) sender = await waitSender(300);
      // 否则先把桌面切到这个故事（stories 列表里找不到就不能假装成功）
      if (!sender) {
        await enterRef.current(story, "story");
        sender = await waitSender(6000);
      }
      if (!sender) {
        await rejectPhone(p.requestId, "电脑上没能打开这个故事 —— 先在电脑上打开它再发");
        return;
      }
      void sender(p.text || "", p);
    };

    void listen<PhoneForward>("mobile-send", (e) => {
      if (alive) void handle(e.payload);
    }).then((f) => {
      un = f;
    });

    return () => {
      alive = false;
      un?.();
    };
  }, []);
}
