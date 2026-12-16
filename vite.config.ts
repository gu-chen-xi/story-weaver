import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      // 2026-12-16：开发态数据根在项目里（data/，WebView2 的 EBWebView-dev 缓存也在里面）。
      // Vite 的监听会扫到 WebView2 正在写的 .tmp → EBUSY "file watcher error"。
      // 这些不是前端源码：data/（含 temp）、.tmp/、dist/ 一并忽略（src-tauri 的 target 也在此）。
      ignored: ["**/src-tauri/**", "**/data/**", "**/.tmp/**", "**/dist/**"],
    },
  },
});
