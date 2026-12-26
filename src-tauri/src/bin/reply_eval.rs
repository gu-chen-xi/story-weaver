//! 主回复质量回归评测 CLI（不注册为 Tauri 命令，不参与线上）。
//!
//! 用法见 `npm run eval:reply -- --help`。

fn main() {
    std::process::exit(app_lib::reply_eval::cli_main());
}
