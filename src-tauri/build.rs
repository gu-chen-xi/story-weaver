fn main() {
    // Windows：清单（manifest）改由本脚本统一发，见文件末尾的说明。
    // 必须先用 `new_without_app_manifest()` 让 tauri-build **不要**把清单写进
    // resource.lib —— 否则 bin 目标会同时拿到 resource.lib 里的 RT_MANIFEST 和
    // 我们这边 /MANIFEST:EMBED 生成的清单，CVTRES 直接报 CVT1100（资源重复）。
    let attrs = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    tauri_build::try_build(attrs).expect("tauri-build 失败");

    // 把**构建时间**编进二进制：界面上显示，用于回答"我现在跑的是哪一版"。
    // —— 起因（2026-10-18）：用户以为在用新构建，其实窗口还是旧的（运行目录里的 exe 没更新/旧进程没关），
    //    排查只能看文件时间戳，很不直观。
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=DW_BUILD_TS={secs}");

    // 清单 → **所有**链接产物（2026-12-02，cargo test --lib 报 0xc0000139）。
    //
    // 踩过的坑，三条都试过：
    //   ① `cargo:rustc-link-arg-bins`（tauri-build 原来的做法）：测试二进制拿不到清单。
    //   ② `cargo:rustc-link-arg-tests`：cargo 只覆盖 tests/ 目录的集成测试，
    //      `cargo test --lib` 的 lib 单元测试目标不在其内（还是没清单）。
    //   ③ `cargo:rustc-link-arg=resource.lib`：bin 会连同一份 resource.lib 两次 → CVT1100。
    // 所以改成：清单不写进 resource.lib，改由 `rustc-link-arg` 发给**每个**链接产物。
    // 内容与 tauri-build 的默认清单一致（只有 Common-Controls v6 依赖；DPI 走的是
    // tauri 运行时的 API，不靠清单）。
    //
    // 没有这份清单时：rfd / tauri-plugin-dialog 的消息框会静态导入
    // `comctl32.dll!TaskDialogIndirect`，而该导出只有 comctl32 **v6** 才有
    // （System32 里是 v5.82）→ 进程还没进 main 就被加载器判
    // STATUS_ENTRYPOINT_NOT_FOUND（0xc0000139），没有任何输出。
    if cfg!(windows) {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
             version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }

    // **不要**写 cargo:rerun-if-changed=build.rs（2026-11-02 用户截图暴露）：
    // 一旦写了这条，构建脚本就**只在 build.rs 自己变化时**才重跑 → DW_BUILD_TS 停在
    // 上次改 build.rs 的那一刻，界面上的"构建时间"永远是旧值（截图里显示 11-01 22:58）。
    // 什么都不写才是想要的行为：包里任何文件变了都会重跑，时间戳跟着更新。
}
