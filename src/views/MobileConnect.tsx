// 手机连接（feat/ios-remote，2026-12-01）
//
// 放在设置页里：显示配对码、剩余时间、手机该访问的地址，以及「重新生成 / 踢掉」。
//
// 为什么让用户手动复制地址而不是扫二维码：二维码要引一个库（多一份依赖 + 许可审查），
// 而局域网地址就一行字，手机浏览器手输一次也就几秒。

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { expectedError } from "../lib/errors";
import { T } from "../theme";

type MobileStatus = {
  code: string;
  remaining_secs: number;
  code_alive: boolean;
  paired: boolean;
  remote: string | null;
  port: number;
  lan_ip: string;
  url: string;
  /// 候选地址：第一个最可能对，后面的是多网卡时的退路
  urls: string[];
};

export function MobileConnect() {
  const [st, setSt] = useState<MobileStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState("");

  const refresh = async () => {
    try {
      setSt(await invoke<MobileStatus>("mobile_status"));
    } catch (e) {
      // 读不到配对状态不该弹错误（桌面正常用不受影响），只记一笔
      expectedError("读取手机配对状态失败", e);
    }
  };

  useEffect(() => {
    let alive = true;
    const tick = async () => {
      if (!alive) return;
      try {
        const v = await invoke<MobileStatus>("mobile_status");
        if (alive) setSt(v);
      } catch (e) {
        expectedError("刷新手机配对状态失败", e);
      }
    };
    void tick();
    const timer = setInterval(tick, 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  const copy = async (text: string, tag: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(tag);
      setTimeout(() => setCopied(""), 1500);
    } catch (e) {
      // 剪贴板在某些 WebView 环境下不可用 —— 明确的降级：不打扰，用户还能手动选中复制
      expectedError("复制到剪贴板失败（可手动选中复制）", e);
    }
  };

  const regen = async () => {
    setBusy(true);
    try {
      await invoke("mobile_regenerate");
      await refresh();
    } finally {
      setBusy(false);
    }
  };

  const kick = async () => {
    setBusy(true);
    try {
      await invoke("mobile_kick");
      await refresh();
    } finally {
      setBusy(false);
    }
  };

  const mins = st ? Math.floor(st.remaining_secs / 60) : 0;
  const secs = st ? st.remaining_secs % 60 : 0;
  const codeAlive = !!st?.code_alive;

  return (
    <div style={{ marginTop: 14, paddingTop: 14, borderTop: `1px solid ${T.line}` }}>
      <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 8 }}>
        <span style={{ fontSize: 12.5, fontWeight: 700, color: T.text1 }}>📱 手机连接</span>
        <span style={{ fontSize: 10.5, color: T.text3 }}>能看能发 · 需同一 Wi-Fi</span>
        <span style={{ marginLeft: "auto", fontSize: 10.5, color: st?.paired ? T.ok : T.text3 }}>
          {st?.paired ? "已配对" : "未配对"}
        </span>
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
        <div
          onClick={() => codeAlive && st && copy(st.code, "code")}
          title={codeAlive ? "点击复制" : "码已失效，点「重新生成」"}
          style={{
            fontFamily: "ui-monospace, monospace",
            fontSize: 22,
            letterSpacing: "0.18em",
            fontWeight: 700,
            padding: "6px 12px",
            borderRadius: 8,
            background: T.fill,
            border: `1px solid ${codeAlive ? T.accent : T.line}`,
            color: codeAlive ? T.accent : T.text3,
            cursor: codeAlive ? "pointer" : "default",
            userSelect: "all",
          }}
        >
          {st?.code ?? "------"}
        </div>
        <div style={{ fontSize: 11.5, color: codeAlive ? T.text2 : T.dangerText, lineHeight: 1.6 }}>
          {codeAlive ? `还剩 ${mins}:${String(secs).padStart(2, "0")}` : "已失效或已作废 —— 重新生成一个"}
          <br />
          <span style={{ color: T.text3 }}>{copied === "code" ? "已复制 ✓" : "码 5 分钟内有效，输错 3 次作废"}</span>
        </div>
      </div>

      <div style={{ marginTop: 10, fontSize: 11.5, color: T.text2, lineHeight: 1.8 }}>
        手机浏览器打开：
        <span
          onClick={() => st && copy(st.url, "url")}
          title="点击复制"
          style={{
            fontFamily: "ui-monospace, monospace",
            color: T.info,
            marginLeft: 4,
            cursor: "pointer",
            userSelect: "all",
          }}
        >
          {st?.url ?? `http://<本机IP>:17321/m`}
        </span>
        <span style={{ color: T.text3, marginLeft: 6 }}>{copied === "url" ? "已复制 ✓" : ""}</span>
      </div>

      {(st?.urls?.length ?? 0) > 1 && (
        <div style={{ marginTop: 4, fontSize: 10.5, color: T.text3, lineHeight: 1.7 }}>
          连不上就试试这几个：
          {st!.urls.slice(1).map((u) => (
            <span
              key={u}
              onClick={() => void copy(u, u)}
              title="点击复制"
              style={{ fontFamily: "ui-monospace, monospace", color: T.info, marginLeft: 8, cursor: "pointer", userSelect: "all" }}
            >
              {u}
            </span>
          ))}
        </div>
      )}

      <div style={{ marginTop: 10, display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
        <button
          className="btn-press"
          onClick={() => void regen()}
          disabled={busy}
          style={{
            height: 30,
            padding: "0 14px",
            borderRadius: 8,
            border: "none",
            background: "linear-gradient(135deg,#FF7A18,#ff9a45)",
            color: T.onAccent,
            fontSize: 12,
            fontWeight: 700,
            cursor: busy ? "not-allowed" : "pointer",
          }}
        >
          重新生成（踢掉已连设备）
        </button>
        {st?.paired && (
          <button
            className="btn-press"
            onClick={() => void kick()}
            disabled={busy}
            style={{
              height: 30,
              padding: "0 12px",
              borderRadius: 8,
              border: `1px solid ${T.line}`,
              background: T.panel2,
              color: T.text2,
              fontSize: 12,
              cursor: busy ? "not-allowed" : "pointer",
            }}
          >
            只踢掉设备（保留当前码）
          </button>
        )}
        {st?.remote && <span style={{ fontSize: 10.5, color: T.text3 }}>{st.remote}</span>}
      </div>

      <div style={{ marginTop: 8, fontSize: 10.5, color: T.text3, lineHeight: 1.7 }}>
        手机端能看剧情、<b>也能发消息</b>（生成在电脑上跑）；拿不到任何 Key。
        {st?.lan_ip === "127.0.0.1" && (
          <span style={{ color: T.warn }}>（没检测到局域网地址，确认电脑已连 Wi-Fi）</span>
        )}
      </div>
    </div>
  );
}
