import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Tauri CLI 包装：dev 模式固定使用**仓库根的 `data/`**（与直接启动 debug exe 一致），
// 打包构建不注入该变量。
//
// 2026-12-07 改：原先是 `src-tauri/target/debug/data` —— 那位置在 `target/` 下面，
// 一次 `cargo clean`（清 dev profile）就把 dev 的全部故事删了（12-02 真丢过一次），
// 而且和正式版的 `%APPDATA%` 分裂成两套库。现在 dev 用 `<仓库根>/data`：
// 工作区内（一定可写）、`.gitignore` 已忽略、和 cargo clean 无关。见错误合集 E-BOOT-07。
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const args = process.argv.slice(2);
const env = { ...process.env };
const devData = join(root, "data");
const devLibrary = join(devData, "library", "default", "library.db");

if (args[0] === "dev" && !env.DREAMWEAVER_DATA_DIR?.trim()) {
  env.DREAMWEAVER_DATA_DIR = devData;
  console.log(`[tauri] dev 数据根 = ${devData}${existsSync(devLibrary) ? "" : "（尚无 library.db，将初始化）"}`);
}

const cli = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");
const result = spawnSync(process.execPath, [cli, ...args], { cwd: root, env, stdio: "inherit" });
if (result.error) {
  console.error(result.error.message);
  process.exit(1);
}
process.exit(result.status ?? 1);
