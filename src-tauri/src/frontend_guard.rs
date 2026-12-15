// 前端结构守卫（`cargo test` 会跑）。
//
// 为什么需要它：`src/App.tsx` 曾经长到 **6788 行 / 159 个 useState**，
// 所有页面、所有逻辑挤在一个组件里，改一处要在六千行里翻。
// 2026-10-17 做了第一轮拆分（类型/主题/常量/纯函数/两个页面）。
//
// 这些断言防两件事：
//   ① **回涨**：以后往 App.tsx 里继续堆，行数超上限就红。
//   ② **回流**：把已经抽出去的模块又抄回 App.tsx（复制粘贴式的"重构"）。
//
// 上限的维护纪律：**只许往下调**。拆分有进展就把上限改小；需要往上调时必须
// 在 ROADMAP 里写明理由 —— 否则这个守卫会慢慢失去意义。

#[cfg(test)]
mod tests {
    /// App.tsx 的源码（编译期嵌入，测试不需要读文件系统）。
    const APP_TSX: &str = include_str!("../../src/App.tsx");
    /// 拆分后的模块，确保它们真的存在且不是空壳。
    const TYPES_TS: &str = include_str!("../../src/types.ts");
    const THEME_TS: &str = include_str!("../../src/theme.ts");
    const CONSTANTS_TS: &str = include_str!("../../src/constants.ts");
    const PARSE_TS: &str = include_str!("../../src/lib/parse.ts");
    // 2026-12-07：桌面与手机端共用的两份纯函数源码（手机页编译期内联，桌面 TS import）
    const MESSAGE_BUBBLES_JS: &str = include_str!("../../src/lib/messageBubbles.js");
    const SENSITIVE_SHARED_JS: &str = include_str!("../../src/lib/sensitiveShared.js");
    const RICH_TSX: &str = include_str!("../../src/lib/rich.tsx");
    const TEMP_PAGE: &str = include_str!("../../src/views/TempPage.tsx");
    const COMPLIANCE_PAGE: &str = include_str!("../../src/views/CompliancePage.tsx");
    const TIMELINE_PAGE: &str = include_str!("../../src/views/TimelinePage.tsx");
    const PORTRAIT_PAGE: &str = include_str!("../../src/views/PortraitPage.tsx");
    const CHARS_PAGE: &str = include_str!("../../src/views/CharsPage.tsx");
    const WORLD_PAGE: &str = include_str!("../../src/views/WorldPage.tsx");
    const PARAMS_PAGE: &str = include_str!("../../src/views/ParamsPage.tsx");
    const PROPOSALS_PAGE: &str = include_str!("../../src/views/ProposalsPage.tsx");
    const PLUGINS_PAGE: &str = include_str!("../../src/views/PluginsPage.tsx");
    const STORY_PANEL: &str = include_str!("../../src/views/StoryPanel.tsx");
    const STORY_INPUT: &str = include_str!("../../src/views/StoryInput.tsx");
    const STORIES_PAGE: &str = include_str!("../../src/views/StoriesPage.tsx");
    const SIDEBAR: &str = include_str!("../../src/views/Sidebar.tsx");
    const STORY_SESSION: &str = include_str!("../../src/hooks/useStorySession.ts");
    const USE_STORY_CATALOG: &str = include_str!("../../src/hooks/useStoryCatalog.ts");
    const USE_STORY_ENTITIES: &str = include_str!("../../src/hooks/useStoryEntities.ts");
    const USE_STORY_PROPOSAL_SESSION: &str =
        include_str!("../../src/hooks/useStoryProposalSession.ts");
    const USE_GENERATION_CHANNELS: &str = include_str!("../../src/hooks/useGenerationChannels.ts");
    const APP_HEADER: &str = include_str!("../../src/views/AppHeader.tsx");
    const NAVIGATION: &str = include_str!("../../src/lib/navigation.ts");
    // v3.4：从 App.tsx 抽出的两块业务逻辑 + 分支视图纯函数
    const USE_CHECK_PATCH: &str = include_str!("../../src/hooks/useCheckPatch.ts");
    const USE_COMPLIANCE: &str = include_str!("../../src/hooks/useCompliance.ts");
    const BRANCH_VIEW: &str = include_str!("../../src/lib/branchView.ts");
    const USE_PLUGINS: &str = include_str!("../../src/hooks/usePlugins.ts");
    // v3.4：关键记忆面板（表白/承诺/牺牲/背叛，每种只记第一次）
    const KEY_MEMORIES: &str = include_str!("../../src/views/KeyMemories.tsx");
    // v3.5.2：时间线视图状态与计算 / 纯日期计算
    const USE_TIMELINE_VIEW: &str = include_str!("../../src/hooks/useTimelineView.ts");
    // v3.5.6：A 步（state 按页面归拢）
    // v3.5.7：插件系统拆成契约层 + 内置插件（原来全在 src/plugins.tsx 一个文件里）
    // v3.5.7：示例插件模板（放在 src 下 → tsc 会一直检查它，不会腐烂）
    const PLUGIN_TEMPLATE_MANIFEST: &str = include_str!("../../src/plugins/_template/manifest.ts");
    const PLUGIN_TEMPLATE_PANEL: &str = include_str!("../../src/plugins/_template/panel.tsx");
    const PLUGIN_TEMPLATE_MODULE: &str = include_str!("../../src/plugins/_template/index.tsx");
    const PLUGINS_DOC: &str = include_str!("../../docs/dev/PLUGINS.md");
    const PLUGIN_TYPES: &str = include_str!("../../src/plugins/types.ts");
    const PLUGIN_HOST: &str = include_str!("../../src/plugins/host.ts");
    const PLUGIN_CONFIG: &str = include_str!("../../src/plugins/config.ts");
    const PLUGIN_CARD: &str = include_str!("../../src/plugins/PluginCard.tsx");
    const PLUGIN_REGISTRY_TSX: &str = include_str!("../../src/plugins/registry.tsx");
    const PLUGIN_GEN_PANEL: &str = include_str!("../../src/plugins/builtin/portrait-gen/panel.tsx");
    const PLUGIN_GEN_MANIFEST: &str =
        include_str!("../../src/plugins/builtin/portrait-gen/manifest.ts");
    const USE_TEMP_FILES: &str = include_str!("../../src/hooks/useTempFiles.ts");
    const USE_APP_SETTINGS: &str = include_str!("../../src/hooks/useAppSettings.ts");
    const USE_PORTAITS: &str = include_str!("../../src/hooks/usePortraits.ts");
    const USE_STORY_INPUT_PREFS: &str = include_str!("../../src/hooks/useStoryInputPrefs.ts");
    const TIMELINE_DATES: &str = include_str!("../../src/lib/timelineDates.ts");
    // v3.5.1：时间线段框树（纯布局 + 渲染 + 错误边界）
    const TIMELINE_TREE: &str = include_str!("../../src/views/TimelineTree.tsx");
    // v3.5.4：对话区固定头部的"天数药丸横条"
    const DAY_STRIP: &str = include_str!("../../src/views/DayStrip.tsx");
    const TIMELINE_SEGMENTS: &str = include_str!("../../src/lib/timelineSegments.ts");
    // v3.5.2：逐日节点树（每个节点一个药丸，与段框共用通用布局）
    const TIMELINE_NODES: &str = include_str!("../../src/lib/timelineNodes.ts");
    const USE_GENERATION: &str = include_str!("../../src/hooks/useGeneration.ts");
    // 2026-12-07（E-UI-41）：`mobile-send` 的常驻监听 + 手机消息交接桥
    const USE_MOBILE_BRIDGE: &str = include_str!("../../src/hooks/useMobileBridge.ts");
    const CHECK_REPORT_MODAL: &str = include_str!("../../src/views/CheckReportModal.tsx");
    const INSERT_EVENT_MODAL: &str = include_str!("../../src/views/InsertEventModal.tsx");
    const DIRECTOR_PANEL: &str = include_str!("../../src/views/DirectorPanel.tsx");
    const SETTINGS_MODAL: &str = include_str!("../../src/views/SettingsModal.tsx");
    const EXPORT_MODAL: &str = include_str!("../../src/views/ExportModal.tsx");
    const LIB_CHARS: &str = include_str!("../../src/lib/chars.ts");

    /// 行数上限。当前 **495** 行（`lines()` 口径，2026-11-28 实测）；只许往下调。
    ///
    /// 历史：6788 → 1650（2026-10-17 首轮拆分）→ 1300（2026-10-24 A/B 步重构）→
    /// 1000（2026-11-04 四个弹窗 + 两个 hook 之后收紧到 1k）→
    /// **520**（2026-11-28 App 组合层重构，822 → 495；留 25 行余量）。
    const APP_MAX_LINES: usize = 520;

    fn lines_of(s: &str) -> usize {
        s.lines().count()
    }

    #[test]
    fn app_tsx_must_not_grow_beyond_the_budget() {
        let n = lines_of(APP_TSX);
        assert!(
            n <= APP_MAX_LINES,
            "src/App.tsx 已经 {n} 行，超过上限 {APP_MAX_LINES} 行。\n\
             App.tsx 是单文件单组件（state 与 handlers 已经拆到 hooks/ 与 views/，但仍在往这里接线），继续堆会让改动越来越危险。\n\
             请把新东西放进 src/views/ 或 src/lib/，不要在 App.tsx 里加。\n\
             如果你确实需要提高上限，请在 ROADMAP 里写明理由后再改 APP_MAX_LINES。"
        );
    }

    /// 已经抽出去的顶层定义，不许再出现在 App.tsx 里（防止复制粘贴式回流）。
    #[test]
    fn extracted_modules_must_not_be_reinlined() {
        let forbidden: &[(&str, &str)] = &[
            ("const T = {", "主题色板已移到 src/theme.ts"),
            (
                "const PLUGIN_REGISTRY: PluginDescriptor[] = [",
                "插件注册表已移到 src/plugins/registry.tsx",
            ),
            (
                "const SENSITIVE_WORDS",
                "敏感词表已移到 src/lib/sensitive.ts",
            ),
            (
                "function parseScriptBlocks",
                "剧本解析已移到 src/lib/parse.ts",
            ),
            (
                "function splitPromptSections",
                "提示词分段已移到 src/lib/parse.ts",
            ),
            ("function computeBudget", "预算计算已移到 src/lib/parse.ts"),
            ("const renderBold =", "加粗渲染已移到 src/lib/rich.tsx"),
            ("type Character = {", "数据类型已移到 src/types.ts"),
            (
                "<span>🖼 角色立绘</span>",
                "导演监视器面板已移到 views/DirectorPanel.tsx",
            ),
            (
                "密钥保存在 Windows 凭据管理器（不写入数据库",
                "设置弹窗已移到 views/SettingsModal.tsx",
            ),
            ("📥 导出剧情（TXT）", "导出弹窗已移到 views/ExportModal.tsx"),
            // v3.5.7：旧的"扁平化成行"已删除（段框树用 timelineSegments / 逐日树用 timelineNodes）
            (
                "function buildTreeRows",
                "lib/timelineTree.ts 已删除，不要再抄回 App",
            ),
            // v3.5.6：A 步抽出的四块 state，不许再写回 App
            (
                "const [tempFiles, setTempFiles]",
                "临时文件状态已移到 hooks/useTempFiles.ts",
            ),
            (
                "const loadSettings = async",
                "设置读取已移到 hooks/useAppSettings.ts",
            ),
            (
                "const [portraits, setPortraits]",
                "立绘素材状态已移到 hooks/usePortraits.ts",
            ),
            (
                "const [directors, setDirectors]",
                "剧情输入台偏好已移到 hooks/useStoryInputPrefs.ts",
            ),
            (
                "localStorage.setItem(\"ai.constraints\"",
                "剧情约束的落盘归 hooks/useStoryInputPrefs.ts（键名只许出现一次）",
            ),
            // 2026-11-08：A 步（拆 App.tsx）新抽出的三块，不许再写回
            (
                "const createStory = async",
                "故事动作已移到 hooks/useStoryActions.ts",
            ),
            // 2026-11-28：App 组合层重构新抽出的领域 hooks
            (
                "const [stories, setStories]",
                "故事目录状态已移到 hooks/useStoryCatalog.ts",
            ),
            (
                "const [chars, setChars]",
                "角色/世界观/关系状态已移到 hooks/useStoryEntities.ts",
            ),
            (
                "const [proposals, setProposals]",
                "提案/快照/日志状态已移到 hooks/useStoryProposalSession.ts",
            ),
            (
                "const [pluginState, setPluginState]",
                "插件与生成通道状态已移到 hooks/useGenerationChannels.ts",
            ),
            (
                "roleDefaultStory",
                "扮演角色默认值已移到 hooks/useRoleDefaults.ts",
            ),
            (
                "可以连点几天 = 范围",
                "回顾选择弹窗已移到 views/RecallPickerModal.tsx",
            ),
        ];
        for (needle, why) in forbidden {
            assert!(
                !APP_TSX.contains(needle),
                "App.tsx 里又出现了 `{needle}` —— {why}，请改成 import，不要抄回来。"
            );
        }
    }

    /// `PluginsPage` 只许**遍历注册表**，不许按具体插件 id 分支。
    ///
    /// 为什么：这正是 v3.5.7 重构要消灭的东西 —— 页面认识具体插件，
    /// 就意味着"加一个插件要改页面"。徽标 / 手动运行 / 面板全部由
    /// `PluginModule`（`src/plugins/builtin/<id>/`）自己提供。
    #[test]
    fn plugins_page_must_not_branch_by_id() {
        const PAGE: &str = include_str!("../../src/views/PluginsPage.tsx");
        let forbidden = [
            (
                r#"d.id === "portrait-gen""#,
                "立绘生成的差异应写在 plugins/builtin/portrait-gen/",
            ),
            (
                r#"PLUGIN_REGISTRY"#,
                "页面应遍历 BUILTIN_PLUGINS（含面板），而不是只有元信息的旧注册表",
            ),
        ];
        for (needle, why) in forbidden {
            assert!(
                !PAGE.contains(needle),
                "PluginsPage.tsx 里又出现了 `{needle}` —— {why}"
            );
        }
    }

    /// 示例模板**不许被注册**：它只在 `src` 里当"可编译的例子"，
    /// 一旦进了注册表就会变成界面上第四个卡片（"示例插件"）—— 那不是功能，是噪音。
    #[test]
    fn plugin_template_must_not_be_registered() {
        const REGISTRY: &str = include_str!("../../src/plugins/registry.tsx");
        assert!(
            !REGISTRY.contains("_template") && !REGISTRY.contains("TEMPLATE_MODULE"),
            "plugins/registry.tsx 里引用了示例模板 —— 模板只该待在 src/plugins/_template/ 当例子"
        );
        // 模板必须仍然使用契约里的类型（不是自己另写一套）
        for (src, needle, why) in [
            (
                PLUGIN_TEMPLATE_MANIFEST,
                "PluginDescriptor",
                "manifest 必须用契约里的 PluginDescriptor",
            ),
            (
                PLUGIN_TEMPLATE_MODULE,
                "PluginModule",
                "index 必须导出 PluginModule",
            ),
        ] {
            assert!(src.contains(needle), "模板缺少 `{needle}` —— {why}");
        }
    }

    /// 插件开发文档必须还在，且写清"三步加插件"（防止文档被删了没人发现）。
    #[test]
    fn plugin_docs_must_explain_the_three_steps() {
        for needle in [
            "## 二、三步加一个插件",
            "manifest.ts",
            "index.tsx",
            "registry.tsx",
        ] {
            assert!(
                PLUGINS_DOC.contains(needle),
                "docs/dev/PLUGINS.md 里找不到 `{needle}` —— 文档是不是被删改了？"
            );
        }
    }

    /// 抽出的模块必须真的承载内容（不是只留个空壳骗过上面的检查）。
    #[test]
    fn extracted_modules_carry_real_content() {
        let checks: &[(&str, &str, usize)] = &[
            ("types.ts", TYPES_TS, 100),
            ("theme.ts", THEME_TS, 20),
            ("constants.ts", CONSTANTS_TS, 80),
            // 2026-12-07：消息泡/协议行/导演前缀都抽到 lib/messageBubbles.js（桌面+手机共用），
            // parse.ts 从 150 行降到 147 —— 下限跟着下调（只许往下，别借机把内容抄回去）。
            ("lib/parse.ts", PARSE_TS, 140),
            ("lib/rich.tsx", RICH_TSX, 10),
            ("views/TempPage.tsx", TEMP_PAGE, 40),
            ("views/CompliancePage.tsx", COMPLIANCE_PAGE, 120),
            ("views/TimelinePage.tsx", TIMELINE_PAGE, 120),
            ("views/PortraitPage.tsx", PORTRAIT_PAGE, 600),
            ("views/CharsPage.tsx", CHARS_PAGE, 450),
            ("views/WorldPage.tsx", WORLD_PAGE, 380),
            ("views/ParamsPage.tsx", PARAMS_PAGE, 380),
            ("views/ProposalsPage.tsx", PROPOSALS_PAGE, 350),
            ("views/PluginsPage.tsx", PLUGINS_PAGE, 150),
            ("views/StoryPanel.tsx", STORY_PANEL, 280),
            // C1（2026-10-18）：生成流抽到 hooks/useGeneration.ts 后，StoryInput 只剩渲染
            ("views/StoryInput.tsx", STORY_INPUT, 200),
            ("views/StoriesPage.tsx", STORIES_PAGE, 80),
            ("views/Sidebar.tsx", SIDEBAR, 130),
            ("hooks/useStorySession.ts", STORY_SESSION, 300),
            ("hooks/useStoryCatalog.ts", USE_STORY_CATALOG, 30),
            ("hooks/useStoryEntities.ts", USE_STORY_ENTITIES, 30),
            (
                "hooks/useStoryProposalSession.ts",
                USE_STORY_PROPOSAL_SESSION,
                25,
            ),
            (
                "hooks/useGenerationChannels.ts",
                USE_GENERATION_CHANNELS,
                25,
            ),
            ("views/AppHeader.tsx", APP_HEADER, 25),
            ("lib/navigation.ts", NAVIGATION, 15),
            // 生成流（发送 / 停止 / 4 个流式事件）—— 逐字从 StoryInput 搬来，行为不变
            ("hooks/useGeneration.ts", USE_GENERATION, 240),
            // C2（2026-10-18）：两个弹窗从 App.tsx 抽出（检查报告 / 插入事件）
            ("views/CheckReportModal.tsx", CHECK_REPORT_MODAL, 120),
            ("views/InsertEventModal.tsx", INSERT_EVENT_MODAL, 40),
            ("lib/chars.ts", LIB_CHARS, 20),
            // 2026-10-20：导演监视器面板从 App.tsx 抽出（物理搬家，JSX 一字未改）
            ("views/DirectorPanel.tsx", DIRECTOR_PANEL, 200),
            // 2026-10-20：设置弹窗 / 导出弹窗抽出（JSX 原样搬 + 草稿 state 一并搬入）
            ("views/SettingsModal.tsx", SETTINGS_MODAL, 150),
            ("views/ExportModal.tsx", EXPORT_MODAL, 60),
            // v3.4：从 App.tsx 抽出的两块业务逻辑 + 分支视图纯函数
            ("hooks/useCheckPatch.ts", USE_CHECK_PATCH, 150),
            ("hooks/useCompliance.ts", USE_COMPLIANCE, 40),
            ("lib/branchView.ts", BRANCH_VIEW, 60),
            ("hooks/usePlugins.ts", USE_PLUGINS, 120),
            ("views/KeyMemories.tsx", KEY_MEMORIES, 120),
            ("hooks/useTimelineView.ts", USE_TIMELINE_VIEW, 80),
            // v3.5.6：A 步抽出的四块
            // v3.5.7：插件系统的契约层与两个内置插件
            (
                "plugins/_template/manifest.ts",
                PLUGIN_TEMPLATE_MANIFEST,
                20,
            ),
            ("plugins/_template/panel.tsx", PLUGIN_TEMPLATE_PANEL, 20),
            ("plugins/_template/index.tsx", PLUGIN_TEMPLATE_MODULE, 35),
            ("docs/dev/PLUGINS.md", PLUGINS_DOC, 150),
            ("plugins/types.ts", PLUGIN_TYPES, 60),
            ("plugins/host.ts", PLUGIN_HOST, 15),
            ("plugins/config.ts", PLUGIN_CONFIG, 10),
            ("plugins/PluginCard.tsx", PLUGIN_CARD, 90),
            ("plugins/registry.tsx", PLUGIN_REGISTRY_TSX, 25),
            (
                "plugins/builtin/portrait-gen/panel.tsx",
                PLUGIN_GEN_PANEL,
                250,
            ),
            (
                "plugins/builtin/portrait-gen/manifest.ts",
                PLUGIN_GEN_MANIFEST,
                8,
            ),
            ("hooks/useTempFiles.ts", USE_TEMP_FILES, 30),
            ("hooks/useAppSettings.ts", USE_APP_SETTINGS, 50),
            ("hooks/usePortraits.ts", USE_PORTAITS, 35),
            ("hooks/useStoryInputPrefs.ts", USE_STORY_INPUT_PREFS, 45),
            ("lib/timelineDates.ts", TIMELINE_DATES, 25),
            ("views/TimelineTree.tsx", TIMELINE_TREE, 180),
            ("views/DayStrip.tsx", DAY_STRIP, 60),
            ("lib/timelineSegments.ts", TIMELINE_SEGMENTS, 200),
            ("lib/timelineNodes.ts", TIMELINE_NODES, 120),
            // 桌面 + 手机共用的两份源码：被掏空 = 两边一起退化，必须守着
            ("lib/messageBubbles.js", MESSAGE_BUBBLES_JS, 150),
            ("lib/sensitiveShared.js", SENSITIVE_SHARED_JS, 120),
        ];
        for (name, src, min) in checks {
            let n = lines_of(src);
            assert!(
                n >= *min,
                "src/{name} 只有 {n} 行（应至少 {min} 行）—— 拆分是不是被回退了？"
            );
        }
    }

    /// 拆分后的模块应该用 `export` 暴露，而不是靠全局。
    #[test]
    fn extracted_modules_export_their_symbols() {
        for (name, src) in [
            ("types.ts", TYPES_TS),
            ("theme.ts", THEME_TS),
            ("constants.ts", CONSTANTS_TS),
            ("lib/parse.ts", PARSE_TS),
            ("hooks/useCheckPatch.ts", USE_CHECK_PATCH),
            ("hooks/useCompliance.ts", USE_COMPLIANCE),
            ("lib/branchView.ts", BRANCH_VIEW),
            ("hooks/usePlugins.ts", USE_PLUGINS),
            ("views/KeyMemories.tsx", KEY_MEMORIES),
            ("hooks/useTimelineView.ts", USE_TIMELINE_VIEW),
            ("lib/timelineDates.ts", TIMELINE_DATES),
            ("views/TimelineTree.tsx", TIMELINE_TREE),
            ("views/DayStrip.tsx", DAY_STRIP),
            ("lib/timelineSegments.ts", TIMELINE_SEGMENTS),
            ("lib/timelineNodes.ts", TIMELINE_NODES),
            ("lib/messageBubbles.js", MESSAGE_BUBBLES_JS),
            ("lib/sensitiveShared.js", SENSITIVE_SHARED_JS),
        ] {
            assert!(
                src.contains("export "),
                "src/{name} 里没有任何 export —— 拆出来的东西必须能被 import"
            );
        }
    }

    // ───────────── 前端单元测试的守卫 ─────────────
    //
    // 前端测试是 `npm test` 跑的（Node 自带的 node:test，零依赖）。
    // 这里只守两件"被悄悄删掉"的事：
    //   ① package.json 里必须还有 test 脚本；
    //   ② tests/ 里必须有足够多的用例（防止被整体清空后没人发现）。

    const PACKAGE_JSON: &str = include_str!("../../package.json");
    const TEST_PARSE: &str = include_str!("../../tests/parse.test.cjs");
    const TEST_RUNNER: &str = include_str!("../../scripts/test-frontend.mjs");

    #[test]
    fn frontend_test_command_is_wired() {
        assert!(
            PACKAGE_JSON.contains("\"test\"") && PACKAGE_JSON.contains("test-frontend.mjs"),
            "package.json 里缺少 test 脚本（应为 `node scripts/test-frontend.mjs`）—— \
             前端单元测试会悄悄消失。"
        );
        assert!(
            TEST_RUNNER.contains("node:test") || TEST_RUNNER.contains("--test"),
            "scripts/test-frontend.mjs 看起来已经调不动 node 的测试运行器了。"
        );
    }

    // 「本地跑得起的那份 exe」的构建守卫（2026-10-25，E-BOOT-03 复发后补）。
    // 守的是**守卫本身别被拆掉**：脚本在、固定带特性、并且真的去查 dev 标志。
    const SYNC_RUN: &str = include_str!("../../scripts/sync-run.mjs");

    #[test]
    fn sync_run_guard_still_checks_the_dev_flag() {
        assert!(
            PACKAGE_JSON.contains("sync:run") && PACKAGE_JSON.contains("sync-run.mjs"),
            "package.json 里没有 sync:run 脚本 —— 构建守卫会悄悄失效（E-BOOT-03 靠它守着）"
        );
        assert!(
            SYNC_RUN.contains("--features") && SYNC_RUN.contains("custom-protocol"),
            "scripts/sync-run.mjs 没有强制带 custom-protocol 特性"
        );
        assert!(
            SYNC_RUN.contains("cargo:rustc-cfg=dev"),
            "scripts/sync-run.mjs 不再检查构建脚本输出里的 `cargo:rustc-cfg=dev` —— dev 版会被放过去"
        );
    }

    /// 用例数量下限：只许加，不许减到这个数以下。
    #[test]
    fn frontend_tests_are_not_hollowed_out() {
        let cases = TEST_PARSE.matches("test(\"").count();
        assert!(
            cases >= 30,
            "tests/parse.test.cjs 只剩 {cases} 个用例（应 ≥30）—— 测试是不是被删了？"
        );
        // 覆盖到的关键函数，缺一个都说明测试缩水了
        for func in [
            "parseScriptBlocks",
            "splitPromptSections",
            "computeBudget",
            "parseDebugHistory",
            "parseDirector",
            "stripDirector",
            "estimateTokens",
        ] {
            assert!(
                TEST_PARSE.contains(func),
                "tests/parse.test.cjs 里已经没有针对 `{func}` 的测试了"
            );
        }
    }

    /// 导演监视器面板的**区块顺序**是用户明确指定的，不许随手调换：
    /// 角色立绘 → 当前角色卡 → 关系图谱 → 🧩 上下文概览 → 🧾 摘要管理 → 🔍 回顾试算。
    ///
    /// 为什么要守卫：这几块在历史上被搬过一次（`摘要管理` 曾插错位置到面板外面，
    /// 用户反馈"看不见"）。现在它是独立文件了，用位置比较就能低成本锁住顺序。
    #[test]
    fn director_panel_keeps_user_specified_order() {
        // 2026-11-19：这些标题前面的 emoji 换成了大肥鱼图标集，针脚跟着改成"图标 + 文案"，
        // 仍然只在这个文件里唯一命中（文件头注释里的同名文字不含 `<Icon …>`）。
        let needles = [
            ("<Icon name=\"image\" size={12} /> 角色立绘", "角色立绘"),
            ("<Icon name=\"card\" size={12} /> 当前角色卡", "当前角色卡"),
            ("<Icon name=\"network\" size={12} /> 关系图谱", "关系图谱"),
            ("<ContextPanel storyId", "🧩 上下文概览"),
            ("<PhaseManager", "🧾 摘要管理"),
            ("<RecallDebug storyId", "🔍 回顾试算"),
        ];
        let mut last = 0usize;
        for (needle, name) in needles {
            let pos = DIRECTOR_PANEL.find(needle).unwrap_or_else(|| {
                panic!("DirectorPanel.tsx 里找不到「{name}」（{needle}）—— 是不是被删了？")
            });
            assert!(
                pos >= last,
                "DirectorPanel.tsx 的区块顺序被改乱了：「{name}」出现在上一块之前。\n\
                 正确顺序：角色立绘 → 当前角色卡 → 关系图谱 → 🧩 上下文概览 → 🧾 摘要管理 → 🔍 回顾试算"
            );
            last = pos;
        }
    }

    /// 2026-11-07（安全审计 F-05）：**插件不许直接 import invoke**。
    ///
    /// E-UI-38（2026-12-05）：手机转发必须把 **同一个 requestId** 传下去；
    /// E-UI-39（2026-12-07）：还要把"手机正在看的那一天"（storyId / nodeId）传下去；
    /// E-UI-41（2026-12-07）：监听必须挂在 **App 层**（`useMobileBridge`），
    /// 不能挂在只在剧情页渲染的 `useGeneration` 里 —— 否则停在设置/首页时没人接。
    ///
    /// 漏了 requestId 的后果不是"少一个字段"：`gen_bus` 按手机那个 id 记账，桌面再造一个 →
    /// `is_mine` 判不过 → 手机只收到 start、之后永远没增量，总线还会卡死在"正在生成"。
    /// 漏了 storyId/nodeId 的后果：生成写到桌面当前那天，手机上刷新就是"消息不见了"。
    #[test]
    fn mobile_forward_keeps_the_same_request_id() {
        assert!(
            USE_MOBILE_BRIDGE.contains("listen<PhoneForward>(\"mobile-send\""),
            "mobile-send 的监听必须常驻在 useMobileBridge（App 层），E-UI-41"
        );
        assert!(
            APP_TSX.contains("useMobileBridge("),
            "App 必须挂上 useMobileBridge，否则监听不生效（E-UI-41）"
        );
        assert!(
            USE_GENERATION.contains("phoneSender.current = sendMessage"),
            "useGeneration 必须把 sendMessage 登记给桥（否则桥没有可交接的函数）"
        );
        assert!(
            USE_GENERATION.contains("requestId = fwd?.requestId"),
            "sendMessage 必须沿用手机那条 requestId，不能自己再造一个（E-UI-38）"
        );
        assert!(
            USE_GENERATION.contains("nodeId = fwd.nodeId"),
            "手机正在看的那一天必须传给生成，否则回复会掉进桌面当前那天（E-UI-39）"
        );
    }

    /// 2026-12-15（E-UI-46）：`onClick={sendMessage}` 会把点击事件当成 overrideText 传进 sendMessage
    /// → `event.trim is not a function`，桌面 ➤ 发送按钮点了没反应。
    /// 修复：按钮包成 `() => void sendMessage()`，且 sendMessage 本身只认字符串 override。
    #[test]
    fn send_button_must_not_pass_the_click_event_as_text() {
        assert!(
            !STORY_INPUT.contains("onClick={sendMessage}"),
            "StoryInput 的发送按钮不能写 onClick={{sendMessage}} —— 事件对象会被当成 overrideText"
        );
        assert!(
            STORY_INPUT.contains("onClick={() => void sendMessage()}"),
            "发送按钮要写成 onClick={{() => void sendMessage()}}"
        );
        assert!(
            USE_GENERATION.contains("typeof overrideText === \"string\""),
            "sendMessage 的 overrideText 只认字符串（防事件对象被当作文本）"
        );
    }

    /// 插件跑在同一个 webview 里，直接拿 `invoke` 就能调后端任意命令（删故事、回滚快照…）。
    /// 现在宿主只交 `host.call`，命令名必须落在 `src/lib/pluginCommands.ts` 的白名单里。
    #[test]
    fn plugins_must_not_import_invoke_directly() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/plugins");
        let mut offenders: Vec<String> = Vec::new();
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if matches!(p.extension().and_then(|x| x.to_str()), Some("ts" | "tsx")) {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(&root, &mut files);
        assert!(
            !files.is_empty(),
            "没扫到插件文件，路径不对：{}",
            root.display()
        );
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap_or_default();
            if src.contains("from \"@tauri-apps/api/core\"")
                || src.contains("from '@tauri-apps/api/core'")
            {
                offenders.push(f.display().to_string());
            }
        }
        assert!(
            offenders.is_empty(),
            "插件不许直接 import invoke（要走 host.call + 白名单）：{offenders:#?}"
        );
    }
}
