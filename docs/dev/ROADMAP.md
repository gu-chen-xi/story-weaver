# ROADMAP · 织梦机 / Story-Weaver

> 产品版本 **V3.19.0**（2026-12-16，**已发布**：MSI 10,788,864 / 便携 zip 9,413,991，[Release v3.19.0](https://github.com/gu-chen-xi/story-weaver/releases/tag/v3.19.0)）｜ 本文件最后同步 **2026-12-26**（v3.19.0 之后未发版：外观主题 5 套 + 硬编码色收口 + 手机端补丁，见 12-17 / 12-18 条目；另补开发工具：主回复质量回归评测，见 §一 59）。3.19.0 = 手机端（局域网）：手机浏览器看故事 / 按天翻剧情 / 发消息 / 停止；两端共用消息泡规则；一批实机修复（详见 §一 第 57 条 / §2.3）。3.18.0 = 设定变更判定接模型复核（冲突 / 拒绝 / 承诺三类）+ 修云端空回、测试连接误报、无超时挂死 + 首字更快（流式按需扣留）+ 关系档位只给当前档（提示词 −7.4%）+ 配色 token 化 + App 组合层重构（822 → 495）
>
> **这份文件只回答两个问题**：现在有什么、还差什么。
> 每个"有什么"都标了代码锚点，每个"差什么"都写了为什么没做。
> 历史实现细节（第一批~第五批，108 条）在 [archive/ROADMAP-已完成.md](../archive/ROADMAP-已完成.md)，这里不重复。

---

## 一、现在能用的（逐条核过代码）

| # | 能力 | 用户看到的样子 | 代码锚点 |
|---|---|---|---|
| 1 | **跨天剧情 + 近三天原文** | 切到第 20 天，前 19 天不是全丢，近期原文 + 更早摘要 | `generate_stream.rs` `fit_recap`、`coalesce_with_phases` |
| 2 | **日摘要 + 阶段摘要** | 每天一条摘要；多天再压成阶段摘要，摘要管理面板可看/删/压 | `day_summary` 列、`story_summaries` 表、`PhaseManager.tsx` |
| 3 | **时间流逝（空白期插事件）** | 这条线的天有跳号时，头部「⏳ 插入事件」打开弹窗、在空白期插一天（不建空节点）；时间是连续的则直接提示用「+ 下一天」 | `views/StoryPanel.tsx:290–320`、`lib/timelineDates.ts::pickGap`、`views/InsertEventModal.tsx` |
| 4 | **上下文窗口可配** | 设置里能改，生成参数页显示预算怎么分配的 | `SettingsModal.tsx:95` → `set_config("model.context_window")` |
| 5 | **检查（本地规则 + AI 两层）** | 角色页/世界观页点「检查」，出报告，可一键替换 | `check.rs`、`check_board_struct` / `check_board_ai` / `apply_check_patch` |
| 6 | **演进提案（AI 提议、人拍板）** | 自动分析后入队，确认才落库，可批量/回滚 | `evolution.rs`、`require_approval`（默认 true） |
| 8 | **立绘生成（本地 + 云端）** | 从提示词出图，进素材库，自动记版本与来源 | `generator.rs`、`generator_cloud.rs`（openai / custom 两种）、`stamp_ai_label` |
| 9 | **立绘素材库** | 导入/绑定/分组/版本/来源筛选/导出 | `portraits.rs`、`PortraitPage.tsx` |
| 10 | **分支系统（手动分叉）** | 从任意节点建分支、切换、重命名、删除、树状图看平行故事 | `branch.rs`、`create_branch` / `resolve_branch` |
| 11 | **时间线可视化**（2026-10-24） | 段框树：**段框 / 逐日**两态，点框展开看段内逐天，★ 标分叉点、◇ 标插曲；断链节点按线接回、一个不丢，顶部提示"已接回 N 段" | `lib/timelineSegments.ts`、`lib/timelineNodes.ts`、`views/TimelineTree.tsx` |
| 12 | **设定版本与回滚** | 改设定前自动存临时版本；回滚前有差异预览 | `preview_snapshot` / `rollback_snapshot` |
| 13 | **插件框架**（2026-10-24 统一化） | 插件卡片、能力声明、总开关（管"是否自动跑"，不管手动）；**加插件只动 `plugins/builtin/<id>/` + 注册表一行** | `src/plugins/registry.tsx`、`src/plugins/PluginCard.tsx`、[PLUGINS.md](PLUGINS.md) |
| 14 | **RAG 回顾检索（① 方案 A）**（2026-11-02 改口径） | 识别"上次见面是什么时候"这类回忆意图，按摘要打分取旧日记忆注入；**点名某一天就只给那一天**、范围说法（「第 3 到第 5 天」）交给手动多选、未来天与最近三天一律不给（手动也挡，列表置灰）、试算页明说这轮会不会注入 | `recall.rs`、`recall/score.rs`、`recall_explain` / `recall_intent` / `list_recall_days`、`views/RecallDebug.tsx` |
| 15 | **合规与安全** | AI 图片标识（可见角标 + PNG 元数据）、导出附声明、Key 只进凭据库、CSP 收紧 | `image_stamp.rs`、`export.rs`、`keys.rs`、`tauri.conf.json` |
| 16 | **世界书（触发式注入）**（v3.4） | 世界观里「多而散」的条目只在触发词命中时才进提示词，省 token | `world.rs`、`world_settings.category="世界书"` |
| 17 | **关键记忆**（v3.5，v3.8 改，2026-11-18 改入口） | 承诺/牺牲/背叛每种只记第一次；**表白特殊**：同一张卡累计次数、被拒/被接受可改判（v3.8）。态度判定按「模型标记 > 台词打分 > 未定」。一事件一 Markdown，可改可删可导出。**2026-11-18**：入口从时间线页底部搬到**角色详情卡 →「🧠 记忆」弹窗**，按「含她的 / 全局 / 其它关系组」看（归属是 v3.16 的 `characters:`） | `memory.rs` / `memory/attitude.rs`、`views/MemoryModal.tsx` + `views/KeyMemories.tsx`、`lib/memory.ts`、尾部块 `【关键记忆】` |
| 18 | **关系配合度 + 情绪表演**（v3.5） | 低强度角色会拒绝/拖/谈条件；情绪只定方向、强度定藏露、理智定语量 | `generate_stream/prompt.rs`（【配合度】【情绪表演】段） |
| 19 | **表演标签**（2026-10-24） | 角色卡显示情绪彩色 chip + `动作：…`；「本场」显示上一轮回复里括号段抽出的动作/情绪；后台记一条 `event_logs` | `perform.rs`、`perform_lexicon` / `perform_latest`、`views/DirectorPanel.tsx` |
| 20 | **导演代价（开挂要结账）**（2026-10-27） | 用一次导演指令，AI 在回复最后一行写「〔导演代价〕类型：理由」，软件按类型算分并累计（分支隔离）；攒到 60 分锁住导演指令，账本里可逐条撤销/赦免 | `director.rs`、`views/DirectorLedger.tsx`、`lib/directorGate.ts` |
| 21 | **赦免：求她原谅**（2026-10-27） | 账本里点「请求赦免」→ 弹出盒子（可补一句话）→ 盒子挂在**当天最后一条消息**后面 → 她回〔赦免:同意〕/〔赦免:不同意〕→ 同意才生效并**回补一半**关系。同一条消息最多 3 次、同一个故事日最多 5 次；3 次都没同意再扣 5 点 | `pardon.rs`、`views/StoryInput.tsx`、`views/StoryPanel.tsx`（盒子）、`pardon_requests` 表 |
| 22 | **Token 估算与用量校准**（2026-10-28） | 预算、历史裁剪按新口径（汉字 **0.79** / 英文字母数字 0.20 / 空白 0.12 / 标点 0.39，前后端同系数）；请求带 `include_usage`，参数页「Token 预算」显示「实测 / 估算（偏差）」与最近 50 条均值 | `tokens.rs`、`lib/parse.ts::estimateTokens`、`debug_requests` 的 usage 列 |
| 23 | **三维数值自动变化**（2026-10-29，插件「🌱 三维数值自动变化」**默认关**） | 她受伤/崩溃/被安抚/被当众羞辱时，体力·理智·存在感自己按表变（单条封顶、**存在感正负各自封顶 ±5、互不抵扣**（2026-11-02 改）、同日同类型只算一次、夹 0~100）；类型后面带一句口径（`被当众羞辱（当着人下不来台）`）；监视器列「最近 5 条」+ 单条撤销；关着时仍可手改 | `stat_change.rs`、`src/plugins/builtin/stat-growth/`、`stat_changes` 表 |
| 24 | **关系强度账本**（2026-10-29） | 每次**自动**改关系都留一行（来源/类型/原因/节点/消息），导演账本面板底部「关系变化（最近 5 条）」+ 单条撤销（写反向行、原行标 `revoked`，不能撤两次，夹 0~100）| `relation_ledger.rs`、`relation_changes` 表、`views/DirectorLedger.tsx` |
| 25 | **日结（摘要 + 作息）与时段标记**（2026-10-29） | 点「下一天」结算这一天：有剧情才调模型，输出摘要 + `〔作息〕角色：睡好\|熬夜`（睡好 +15 体力/+4 理智、熬夜 −10；**没被点名的角色按「普通的一夜」+10 体力**，2026-11-02 起）；输入台可切早/午/晚，默认早、换天复位，只在变档处显示。日结也会顺手判「她有没有主动告白」 | `timeline/day_close.rs`、`views/StoryInput.tsx` |
| 26 | **历史章节 + 按章导出**（2026-10-30） | 左栏「📖 历史章节」：把已经写好的天手动圈成章（**一天只属一章**、章序按分支各自编号），卡片墙 / 状态看板两种看法，四张统计卡（进度 / 字数 / 未归章 / 伏笔），「📚 导出全书」按章拼一份、未归章收末尾、带 AI 声明 | `chapters.rs`、`views/ChaptersPage.tsx`、`lib/chapters.ts`、`chapters` + `chapter_nodes` 表 |
| 27 | **本章目标注入**（2026-10-30） | 一章一句方向，生成时进尾部块（**默认开**、空目标零 token、块内不含数字）；章卡可编辑目标/目标字数/状态 | `outline.rs`（`outline.inject`）、`generate_stream.rs` 尾部块 |
| 28 | **伏笔台账**（2026-10-30） | 手标 + 规则扫描提议（可接受/拒绝）；逾期只对"已埋下"且超窗口章数（默认 3）**现算不落库**；埋设章 / 计划回收一眼可见 | `foreshadow.rs`、`foreshadows` 表、`views/ChaptersPage.tsx` 底部伏笔区 |
| 29 | **承诺三态与结算**（2026-10-30） | 承诺可多条并存，各带 待兑现/已兑现/未兑现 三态，记忆卡徽标可点着改；`〔承诺〕兑现/未兑现` 协议结算，front matter 记 `model`/`manual`；判定 v2 排除否定/威胁/转述/条件句 | `promise.rs`、`memory.rs`（`settle_promise_in` / `memory_promise_state`）、`views/KeyMemories.tsx` |
| 30 | **记忆可见性按祖先链 + 导演代价衰减**（2026-10-30） | 嵌套分支读得到父分支的承诺、兄弟分支互不可见（注入与界面同一判据）；导演代价每满 10 个故事日 −5 分（最低 0，读取时现算） | `memory.rs::branch_visible` / `ancestors_of`、`director.rs::decayed_score` |
| 31 | **Ollama 本地模型（主模型单路）**（2026-10-31，**3.13 改走原生接口**） | 插件页第一张卡：填地址（默认 `127.0.0.1:11434`）、「检查连接」读出 `/api/version`、填模型名、选上下文（32k~1M）、「测试对话」发一句验证。**开着 → 主模型走本地；关掉 → 回云端**；连不上或没填模型名**直接报错、不静默回落**。软件**不下载、不启动** Ollama。3.13 起主对话走原生 `/api/chat`（NDJSON）：上下文档位**真的下发**成 `num_ctx`，`done` 块回填真实用量，请求不带 Authorization | `ollama.rs`、`src/plugins/builtin/ollama/`、`ollama_get/set/probe/test_chat`、`generate_stream.rs` 的 `chat_override` |
| 32 | **本地模型扫描伏笔**（2026-10-31） | 伏笔区多一个「🧠 本地扫描伏笔」：按章分批（每批 2 章 = 全部日摘要 + 本批原文）交给本地模型，结果进同一个「提议」列表（来源 `local`）；有轮次进度条；每章不限、单次 20 条封顶 | `lib.rs::scan_foreshadow_local`、`foreshadow.rs::parse_local_lines`、`views/ChaptersPage.tsx` |
| 33 | **章编辑改「关联的天」**（2026-10-31） | 编辑章的弹窗里能点选增删关联的天（只列本分支、没被别的章占用的），保存时与章信息一起提交；建错章不用删了重建 | `views/ChaptersPage.tsx::saveDraft`、`chapters.rs::set_nodes_in`、`set_chapter_nodes` |
| 34 | **章 ↔ 天 拖拽**（2026-10-31） | 把章卡上的天拖到别的章 = 改归属；拖回底部「未归章」= 移出。落点高亮 + toast | `views/ChaptersPage.tsx::moveDay`、`tauri.conf.json` 的 `dragDropEnabled: false` |
| 35 | **请求快照（仅开发构建）**（2026-10-31） | 「开发者工具」只剩这一页：只读查看**当时发给模型的原文**，七个页签（系统提示词 / 尾部协议 / 关键记忆 / 回顾检索 / 历史 / 本轮输入 / AI 回复），可按天筛选、可复制；`【…】` 段高亮 | `snapshots.rs`、`view/DevToolsPage.tsx`、`list_prompt_snapshots` / `get_prompt_snapshot`、`dev_snapshot_guard` |
| 36 | **坏数据自愈（打开故事时）**（2026-10-31） | 树状图不再出现「第 5/6 天都挂第 4 天」的假分叉、也不再出现两张「主线」卡：孤儿节点挂回前一天、无分支主线按 `sort_order` 捋成一条链（都幂等，有真分支的故事不动） | `story_db.rs::repair_orphan_day_parents` / `repair_linear_mainline`、`lib/timelineNodes.ts::buildDayTree` |
| 37 | **数值影响台词**（2026-11-02） | 三维五档 → **台词硬上限**（理智定底子、体力只收紧：理智 0-19 = 每句 ≤15 字 / 本段 ≤3 句，40-59 = ≤40 字 / ≤8 句…），另加**五轴优先级链**（态势＞强度＞理智＞体力＞存在感）；规则进 system、数值与本段口径进尾部，三维全正常时**零注入** | `characters.rs::dialogue_cap` / `performance_rules` / `perf_directive`、`generate_stream.rs` |
| 38 | **敏感词过滤加强**（2026-11-01） | 词表 20 → **70 条**（只收辱骂/脏话）；匹配前归一化（大小写、全角、插空格/符号都拦得住）；修掉「妈妈的」「狗日子」「体操你们」「牛杂碎汤」四处误伤；流式 **8 字留字**不漏词、渲染层再兜一次（生成完不会又变回脏字）、**改历史消息也拦**；导出不过滤（数据要真实） | `src/lib/sensitive.ts`、`hooks/useGeneration.ts`、`views/StoryPanel.tsx`、`tests/sensitive.test.cjs` |
| 39 | **阶段摘要不再重压 + 两容器**（2026-11-02） | 自动压缩尊重已有覆盖，只压"还没被盖住"的天（原来一遍遍重压「第 1~10 天」）；「摘要管理」拆成**已压缩 / 未压缩**两格，带「还能压几段 / 下一段是哪几天」，删一段或清重叠后立即刷新统计 | `timeline/summary.rs`（`phase_plan_stats` / `dedupe_phase_rows`）、`views/PhaseManager.tsx` |
| 40 | **记忆与关系的 3.13 修正**（2026-11-01 ~ 11-02） | ① 表白卡**只认用户那句**（AI 反过来告白不再记成"用户第 1 次"）；② 新增**「她的告白」**卡（由日摘要/日结顺手判，每分支一条）；③ 被拒之后**可以改判**（非表白轮给反向出口，记 `accepted_day`，并补一条关系跃迁提案）；④ **同一轮重复分析不累加**（`last_round` 指纹）；⑤ 关系归属三层：**角色锚点**（我扮演/AI 扮演）＞ 双方名字 ＞ 单关系 | `memory.rs`、`evolution.rs`、`evolution/analyze.rs`、`timeline/summary.rs` |
| 41 | **体力决定「做得到做不到」**（2026-11-03） | 体力很低时力气活**写失败或走形**（搬不动 / 扶不住 / 走两步就得停），硬撑会受伤或被扶住；体力偏低时重活要**借力或求人**；正常以上**不许无端写虚弱**，也不许一句「她突然有了力气」把前面的疲惫抹掉。**表现层**：不改数值结算、不加奖惩循环 | `characters.rs::STAMINA_PLAY` / `performance_rules` / `perf_directive` |
| 42 | **伏笔扫描 v2**（2026-11-03/04） | 「🧠 本地扫描伏笔」改成**一批一章**（轮数 = 章数），前情摘要只带**本批的天 + 往前 3 天**（不再喂全史 —— 阅读惯性会把「无」变成最省力答案）；章号由**后端绑定**、协议里不再写；**双规制**：本地单步只列 6~10 条候选、两步式留给云端；输出**洗掉「用户 / AI」**、容忍漏写「伏笔」二字的 `〔…〕` 行；排障可导出真实提示词 | `lib.rs::scan_foreshadow_local` / `local_scan_system_prompt`、`foreshadow.rs::context_window` / `scrub_actor_words` / `parse_local_lines` |
| 43 | **生成失败重试 + 半截保留**（2026-11-04） | 429 / 5xx / 网络错误 / 超时**自动重试 3 次**（退避 1s / 3s / 9s），**只在还没吐出正文时**重试；最终失败保留已生成的部分、末尾标 `〔失败原因〕…`（界面红色小字，**导出剥掉**）；思考型模型正文为空时给诊断（`describe_empty_reply`） | `generate_stream.rs`（`RETRY_DELAYS_SECS`）、`src/lib/failure.ts`、`export::strip_failure_note`、`ollama::describe_empty_reply` |
| 44 | **生产 CSP 去掉 `script-src 'unsafe-inline'`**（2026-11-04） | 生产只留 `script-src 'self'`（`style-src` 的 inline 保留 —— React 内联样式要用）；**开发模式单独一份 `devCsp`**（内联脚本 + `ws://localhost:5173`，Vite HMR 要）。对应安全审计 F-04 | `src-tauri/tauri.conf.json` 的 `app.security.csp` / `devCsp` |
| 45 | **立绘改走 `portrait://` 协议**（2026-11-05） | `assetProtocol.scope = ["**"]`（= 整个磁盘都能被 webview 读）**下线**。新协议只认**素材库目录里的文件名**：`/` `\` `..` `:` 一律 403，且 percent-decode **之后**才检查（防 `%2F` 绕过）；落点固定在 `portraits_dir()`，读不到就 404。CSP 的 `img-src` / `media-src` 从 `asset:` 换成 `portrait: http://portrait.localhost` | `portrait_protocol.rs`、`src/lib/portraitSrc.ts`、`security_guards.rs`、`tauri.conf.json` |
| 46 | **插件命令白名单（能力域）**（2026-11-07） | 插件**不再能 `import { invoke }`**：宿主机只交 `host.call(name, args)`，`name` 必须在白名单里（13 条 = `ollama_*` 4 + `generator_*` 9），表外直接抛错并列出可用命令。有守卫扫插件目录（出现 `@tauri-apps/api/core` 就红）。安全审计 F-05 的插件那一半 | `src/lib/pluginCommands.ts`、`src/plugins/host.ts`、`frontend_guard.rs` |
| 47 | **命令登记表 + 四条不可逆命令原生确认**（2026-11-07） | 全部已注册命令逐条登记（2026-11-10 删掉没人调用的 `portrait_update`；**当前条数以 `command_registry.rs` 的测试为准**），按 Read / Write / Sensitive / Credential / Dev 分类；测试要求与 `generate_handler![]` **逐条一致**、`delete_/purge_/rollback_/undo_` 开头必须标 `Sensitive`。`delete_story` / `rollback_snapshot` / `purge_temporary_snapshots` / `delete_branch` 弹**系统对话框**（网页里的 confirm 挡不住注入脚本）。F-05 的主窗口那一半 | `command_registry.rs`、`lib.rs::confirm_destructive` |
| 48 | **日结顺手抽「新东西」**（2026-11-05 ~ 11-08） | 日结那一次请求顺带抽〔新角色〕/〔新地点〕/〔新术语〕/〔世界观〕与〔改角色〕/〔改设定〕，**只入队不落库**；一天最多 6 条。**必须先喂【已有角色】【已有设定】清单** —— 不喂时 deepseek-flash 一条都不写。`same_entity` 只并**尾缀变体**（王阿婆=阿婆，阿婆的儿子不算）、被拒绝过的变体不再重提；置信度按"这名字在当天原文出现几次"给分（0.55~0.85）。提案页能看懂新增类、多了类型筛选，按钮叫「确认新增 / 忽略」 | `evolution/new_entity.rs`、`timeline/day_close.rs`、`evolution/proposal.rs`、`views/ProposalsPage.tsx` |
| 49 | **云端扫描伏笔**（2026-11-07） | 章页「☁ 云端扫描伏笔」走**主模型 + 两步式提示词**（一步列细节标 `→ 是/否`，二步只把「否」写成伏笔），`source=cloud`，与本地 / 规则扫描进同一个提议列表。与本地共用 `scan_foreshadow_core`（分批 / 前情窗口 / 解析 / 去重 / 进度），差别只有"调谁 + 哪份提示词"。**每章一次请求、会花 token** | `lib.rs::scan_foreshadow_cloud` / `cloud_scan_system_prompt`、`views/ChaptersPage.tsx` |
| 50 | **跨源图床白名单**（2026-11-08） | 配置键 `portrait.cloud_download_hosts`（逗号 / 分号 / 空白分隔，支持 `*.example.com`）：命中白名单的跨源 host **才带**鉴权头。**白名单不解除本机 / 内网禁令**（防 SSRF 的底线）；`*.b.com` 不命中 `b.com` 本身 | `generator_cloud.rs::host_whitelisted`、`src/plugins/builtin/portrait-gen/panel.tsx` |
| 51 | **图片解码上限（坏图不 panic）**（2026-11-08） | `stamp_ai_label` 解码前设 `image::Limits`（宽/高各 16384）：三十字节的畸形 PNG 在 IHDR 里写 100000×100000，解码器照着分配就是几个 TB —— 现在报「解码失败」。空 / 垃圾 / 截断字节、伪造超大 IHDR 都有测试；`image_size()` 对坏文件返回 `(0,0)`。安全审计最后一条验证 | `image_stamp.rs::decoder_limits`、`portraits/tests.rs` |
| 52 | **输入台改版 + 观感三件**（2026-11-07 ~ 11-09） | 底栏那排工具收进圆形 **「＋」上拉框**（走 Portal、竖排、顺序按用户定）、旁白 / 对话合成一个 `⇄` 切换钮、Token 指示改成 **12px 圆环**（只留百分比）、提交 / 停止改圆形、输入区外层去掉底色与上分隔线；**滚动条平时隐形**（`scrollbar-color`，滚动时出现、停手 3 秒淡出，对话区 + 导演监视器）；**危险按钮按压反馈**（`.btn-press`，28 个）；全站数字 **`tabular-nums`** | `src/views/StoryInput.tsx`、`src/hooks/useSoftScrollbar.ts`、`src/global.css` |
| 53 | **`App.tsx` 981 → 803**（2026-11-08） | 拆出三块：`views/RecallPickerModal.tsx`(101) / `hooks/useStoryActions.ts`(146) / `hooks/useRoleDefaults.ts`(79)，并清掉 8 段抽走后的死注释。守卫上限 **1000 → 900**（余量 **97** 行） | `src/App.tsx`、`frontend_guard.rs` |
| 54 | **超时链路自动化 + 日结请求快照 + 退出事件**（2026-11-08） | ① `timeout_tests` 起一个"只接不答"的端口，断言报「请求超时」且**连不上走 Network 分支**（生产 90s、测试压到 1s）；② 日结这一步也写 `debug_requests`（`model=(日结/摘要模型)`，status 带 `entities=N;sleep=M`）；③ 进程 `ExitRequested` / `Exit` 写进启动日志 —— 下次"窗口无声消失"时，有没有这两行就能区分正常关闭与被外部结束 | `generate_stream/timeout_tests.rs`、`timeline/day_close.rs`、`lib.rs` 的 `.build(...).run(\|_, event\| …)` |
| 55 | **插件按能力域授权**（2026-11-10，**已发版（3.17.0）**） | 白名单从"全局 13 条"变成"**每个插件各自的子集**"：每条命令归属 `ollama` / `portrait-gen` 域，插件必须在 manifest 的 `caps.commandCaps` 里**显式声明**才调得动；宿主给每个插件单独造 `call`（把声明的域烘进闭包），基础 `hostData` 的 `call` 是**默认拒绝**。于是立绘插件调不到 `ollama_*`、数值插件一条也调不到。三条守卫：表自洽 / **按插件扫源码**比对（多调·少声明·声明了不用都红）/ 不许退回全量白名单 | `src/lib/pluginCommands.ts`、`src/lib/pluginInvoke.ts`、`src/views/PluginsPage.tsx`、`src/plugins/types.ts`、`tests/pluginCaps.test.cjs` |
| 56 | **命令面审计（只许增必要的）**（2026-11-10，**已发版（3.17.0）**） | `tests/commandSurface.test.cjs` 把"注册的命令"与"真实消费者"逐条比对：前端字面量 `invoke` / 插件白名单 / 动态调用登记 / 已知未用登记（每条写原因）。新增一条没人调的命令就红；反向也查"调了但没注册"；**已知未用清单过期（命令已经有人用了）同样红**。现状：159 条注册，18 条不在字面量里 —— 其中 10 个 `dev_*`（release 里直接返回错误）、3 个 `export_story_*`（动态 `cmd` 变量）、5 个走插件白名单（`portrait_update` 已于 2026-11-10 删除） | `tests/commandSurface.test.cjs` |
| 57 | **手机端（局域网遥控）**（2026-12-16，**已发版（3.19.0）**；2026-12-02 ~ 12-16 开发） | 手机浏览器打开电脑设置页给出的地址（同一 Wi-Fi / 手机热点）→ 输 6 位配对码 → 看故事 / 按天翻剧情 / 发消息；「停止」两边都能按；桌面删 / 改消息、换天、切后台回来、断网重连、换网换 IP 都有对应处理；手机拿不到 Key、不存剧情 | `src-tauri/src/mobile.rs`（内置 HTTP + SSE，绑 `0.0.0.0:17321`，只局域网）、`src-tauri/mobile-ui/`（独立手机页；与桌面共享 `src/lib/messageBubbles.js` / `sensitiveShared.js` 的气泡与打码规则）、`src-tauri/src/gen_bus.rs`（生成总线）、`src/hooks/useMobileBridge.ts`、`docs/design/手机端生成与状态同步.md`、`docs/design/手机连接设计与取舍.md` |
| 58 | **外观主题**（2026-12-17）：经典（冷灰，默认）/ 暖驼纸·浅 / 雾蓝纸·浅 / 炭褐夜·深 / 墨青夜·深 五套 | 设置弹窗 →「🎨 外观主题」三颗按钮；切换后刷新界面（localStorage `ai.theme` 记住）。只换背景 / 表面 / 文字那组 token（accent 保持品牌橙） | `src/theme.ts`（`THEME_OVERRIDES` / `applyTheme` / `THEMES`）、`src/views/SettingsModal.tsx`、`src/main.tsx`、`tests/theme.test.cjs`、`tests/mobilePage.test.cjs`（手机配色对齐守卫）、`docs/dev/DESIGN.md` §10 |
| 59 | **主回复质量回归评测（开发工具，2026-12-26）**：改提示词后可脚本跑固定场景，看回复质量是否过线 | `npm run eval:reply`；本地 Ollama 被测（走生产 `generate_reply_streaming`）+ 云端独立评委；输出九维评分、硬伤、加权总分与 JSON/Markdown 报告。只测 `chat`/`narr` 主回复，不上线、不做 UI、不写真实库 | `src-tauri/src/reply_eval/`、`src-tauri/src/bin/reply_eval.rs`、`package.json` 的 `eval:reply`、`docs/dev/回复评测.md` |

> ⚠ **这张表的维护规矩**：加功能才加行，删功能要删行。**不要**把"计划做"写进来。

---

> **维护规则**：本文件只记「这一版做了什么 / 还差什么」。
> **踩到的坑一律写进 [错误合集.md](错误合集.md)**（带 E-ID + 症状索引），这里最多留一句「详见 E-XXX」，
> 免得同一个坑在两处各写一遍、然后只改一处。

## 二、还没做的

### 2.1 真欠账（有人问过、也确实没做）

| # | 事项 | 为什么没做 | 现在什么状态 / 下一步 |
|---|---|---|---|
| 1 | ~~**429 / 5xx 自动重试与指数退避**~~ | **已实装（2026-11-04，3.14）** | 最多重试 **3 次**，退避 **1s / 3s / 9s**；**只在还没吐出正文时**重试（开始流式后重试会把同一段正文放两遍）。最终失败保留半截 + 末尾 `〔失败原因〕…`（界面红色小字、导出剥掉）。见 §一 43 |
| 2 | ~~**结构化抽取只覆盖"关系"类**~~ | 用户决定后置，避免"能入队、批不了"的死锁 | **已实装（2026-11-07 / 11-08）**：日结顺手抽「新角色 / 新地点 / 新术语 / 世界观条目」只入队；也支持「改已有条目」（`〔改角色〕`/`〔改设定〕`，应用时核旧值）；跨章去重用 `same_entity`（尾缀变体算同一个，被拒绝过的不再重提）。落地侧 `apply_insert_group` 插入或更新，并打快照 + 审计 |
| 3 | ~~**立绘表情差分 ×4**~~ | **已实装（2026-10-25）** | 按立绘标签切换（`lib/portraitVariants.ts`）：监视器角色卡、素材详情都支持；"×4"那种固定四张的设想已作废 |
| 4 | ~~**立绘主色卡**~~ | **已删除（2026-10-25）** | 取色实现过一版（有 4 条测试），但没有任何消费者，属于纯装饰，用户决定删掉 |
| 5 | ~~**Ollama 本地模型插件**~~ | **已实装（2026-10-31）** | `src/plugins/builtin/ollama/`，`status: "ready"`，主模型单路 + 测试对话 + 本地扫伏笔（§一 31/32）。**没做的只有"模型发现/下拉"与"自动下载启动"** —— 已进 §2.2 明确不做 |
| 6 | ~~**`portrait://` 自定义协议**~~（`assetProtocol.scope=["**"]` 的 C 方案） | 已论证当时风险可接受（不能外发、不能提权），列为后续 | **已实装（2026-11-05）**：`portrait_protocol.rs` 只认文件名（解码后仍拒 `..`/斜杠/盘符），落点固定在 `portraits_dir()`；`assetProtocol` 与 `protocol-asset` feature 都已删除，CSP 换 `portrait:`；SECURITY.md §3.2 已改成"已关闭" |
| 7 | **`App.tsx` 继续拆分** | 已完成本轮 App 组合层重构；后续只在出现明确需求时继续拆 | 现 **495 行**（2026-11-28 按 `lines()` 实测）：页面局部 state 下沉到 `StoryInput` / `StoryPanel` / `CharsPage` / `DirectorPanel` / `ProposalsPage`；`useStorySession` 拆成 catalog / entities / proposal / generation 四个领域 hook；新增 `views/AppHeader.tsx` 与 `lib/navigation.ts`；全局样式迁入 `src/global.css`；删除死 view `relations`。守卫上限 **900 → 520** |
| 8 | ~~**超时链路的运行时验证**~~ | 属"人工验收"，要本地起一个只监听不响应的端口 | **已自动化（2026-11-08）**：`generate_stream::timeout_tests` 起「只接不答」的端口，断言 `send_with_timeout` 报「请求超时（Ns 内没有响应）」；生产 90s，测试用 `DREAMWEAVER_TEST_CONNECT_TIMEOUT_SECS`（夹在 1..=600）压到 1s；另有一条区分「连不上 = Network 分支」 |
| 10 | ~~**伏笔语义扫描（云端大模型那一档）**~~ **已实装（2026-11-07）** | 3.12 做了本地那一档（`source=local`），今天补上云端：`scan_foreshadow_cloud` 走**主模型**+**两步式提示词**（一步列细节并标「→ 是否」，把「否」改写成伏笔），结果 `source=cloud`，同样只进提议 |
| 11 | ~~**章 ↔ 天 拖拽调整**~~ | **已实装（2026-10-31）** | 卡片墙的章卡 + 未归章区都是落点（§一 34）。**状态看板的卡片仍不是落点**（误操作成本高，那条判断没变）；也**没有撤销栈** —— 拖错了再拖回来 |
| 12 | ~~**CSP 的 `script-src` 去掉 `'unsafe-inline'`**~~ | **已实装（2026-11-04，3.14）** | 生产 `script-src` 现在只有 **`'self'`**；`style-src` 的 `'unsafe-inline'` 保留（React 内联样式）。**开发模式单独一份 `devCsp`**（内联脚本 + `ws://localhost:5173`），否则 Vite HMR 直接挂。见 §一 44 / [安全审计 F-04](../archive/安全审计-2026-10-30.md) |
| 13 | ~~**命令白名单 / 能力域**~~ **两半都做完了**：3.15 做了主窗口登记表 + 插件侧 13 条白名单；2026-11-10 补上**按能力域授权**（插件只拿自己声明的域，见 §一 55） | 安全审计 F-05：**160 个已注册命令**对 main 窗口开放（`#[tauri::command]` 标注 161 处，唯一没注册的是 `get_api_key` —— 故意的）；内置插件是**静态 import**、不构成独立攻击面，所以当时是信息级 | **剩下的是隔离，不是授权**：插件与主窗口共享同一个 webview，`caps` 只能挡住"手滑/越界"，挡不住恶意插件。真做外部安装的插件，需要**独立 webview + 独立 capability**；`src/plugins/types.ts` 的 `lazy()` 动态 import 口子开之前，先做这个 |
| 14 | ~~**跨源图床的下载白名单配置键**~~ **已实装（2026-11-08）**：配置键 `portrait.cloud_download_hosts`（逗号/分号分隔，支持 `*.example.com`） | 安全审计 F-01 的取舍：跨源图片地址**不带凭证**，于是"图床在别的域名且要求鉴权"的服务会 401 | 正确解法是加显式白名单键（命中的 host 才带鉴权），而不是把凭证放开；本期只做了拒绝，没做白名单 |
| 15 | ~~**25 个历史命令没注册到 IPC**~~ | **这条本身是错的（3.13 核实后关掉）** | 3.11~3.12 写「标注 158 处、只注册 133 个、25 个没进 handler」—— 那 25 个是把**子模块里的标注**当成了"没注册"，实际 `dev_*` / `portrait_*` / `set_api_key` / `delete_api_key` **全在 `generate_handler![]` 里**。实测：标注 **160** 处、注册 **159** 个，唯一没注册的是 `get_api_key`（**故意的**：前端拿不到明文 Key，安全审计第 6 条）。所以"清理欠账"不存在，欠的是**文档口径** —— 见 [E-DOC-08](错误合集.md) |
| 16 | ~~**低体力影响「做得到做不到」**~~ | **已实装（2026-11-03，3.14）**：**表现层** —— 只影响动作能不能完成，不改数值结算、不加奖惩循环 | 见 §一 41。前提的恢复手段（普通一夜 +10）3.13 已做 |
| 17 | ~~**伏笔扫描 v2**~~（本地扫描，3.14） | ① 一批一章 + 前情窗口；② 双规制（本地单步、云端两步）；③ 判据+四类试过并撤回（7B 负担过大） | **云端那一档也已接（2026-11-07）**：`scan_foreshadow_cloud` 走主模型 + 两步式提示词，结果 `source=cloud`，与本地/规则扫描进同一列表；实测本地要 ~27B 才勉强稳定（§一之补 6） |
| 18 | ~~**本地扫描的跨批候选其实没累积**~~ | `found_now` 声明了却从未被写入 → `prev_found` 恒空，那段设计等于不存在 | **已修（2026-11-08）**：抽成纯函数 `accumulate_prev_found(prev, seen, cap)`（去重 + 上限 10），本轮处理过的候选真的带进下一批；测 2 条 |
| 19 | ~~**`portrait_update` 没人调用**~~（2026-11-10 命令面审计发现） | 界面早就改走 `portrait_update_params`（带 prompt / negative / seed / steps / cfg / model 那一版），旧的这条只剩注册 | **已删除（2026-11-10）**：`lib.rs` 的 handler、`command_registry.rs` 的登记、`portraits/write.rs` 的实现一起删；注册数 **160 → 159**、标注 **161 → 160**，两个守卫验证过 |
| 20 | ~~**插件与主窗口共享 webview**~~ | 插件是同一 webview 里的 JS：`caps` 能力域只能挡住"手滑/越界"，挡不住**恶意**插件 | **随"外部插件"一起关掉（2026-11-10）**：用户决定不做外部安装插件，所以"独立 webview + 独立 capability"这一整套不再排期，已写进 §2.2。`lazy()` 口子保持关闭 |
| 21 | **内置 SQLite 的 CVE-2026-119375**（RUSTSEC-2026-0459，2026-11-09 披露） | 内置 SQLite **3.46.0** < 3.54.0：打开「主库 + 页大小不一致的 -wal」时可能返回未初始化内存（信息泄露，本地、需打开被构造的文件对）。修复版 `libsqlite3-sys` ≥ 0.39，但 **sqlx 0.9 固定 0.30**（截至 2026-11-10 sqlx 最新仍 0.9.0），**我们升不动** | **已缓解 + 等上游**：`db_guard.rs` 在打开库前比对 `-wal` 与主库页大小，不一致直接拒绝并说清处理办法（4 条测试）；`deny.toml` 对该 advisory 的 ignore 写了原因与删除条件。**sqlx 带 libsqlite3-sys ≥0.39 之后，删 ignore、删 `db_guard` 的注释引用，并再评估这道防线要不要留** |
| 22 | ~~**角色视角提示词（对话模式分池）**~~ **已完成（2026-11-14）**：打标 · 装配器 · 配对视角 · 记忆按角色 · 提案按配对 · 换扮演者提示 · 双池对比；设计稿已归档 → [archive/角色视角提示词.md](../archive/角色视角提示词.md)（精简排版规则按用户决定先不动） | **不是省 token（省是顺带），是角色隔离**：AI 只该知道自己角色该知道的事。旁白=全局不动；对话=以 AI 扮演角色为中心的视角（只给她的卡 + `from=她` 的关系 + 全量世界 + 先全量历史） | 设计、装配对照表、四个漏风点、MVP 四步、验收题、8 条注意事项**全在 §七**。做完或决定不做之后，整段移到 [archive/](../archive/) |
| 23 | ~~**尾部装配去重（`tail_view` vs 主链路）**~~ **已合并（2026-11-19）** | 双池对比的"尾部四块"曾是**另抄一份选择逻辑**，抄错就是"预览骗人"；2026-11-14 核对出 3 处差异（只在 `@角色` / 面板聚焦时出现）：① 属性块真实先看 `focus_role`、预览取前 8；② 示例对话真实三级回落（含 `focus_role`/`panel_focus`）、预览只传 `ai_role`；③ 台词取人方式略偏 | **现在 `tail_view.rs` 是唯一实现**：`TailCtx` 强制带 `branch / scope / ai_role / focus_role / panel_focus`，`generate_reply_streaming` 与 `preview_prompt_pair` 都调 `rel_strength_lines` / `char_stat_lines` / `example_dialogue`，三处差异随之消失（+2 测试：focus 收窄属性、面板焦点选示例）。**预览仍拿不到 `@焦点` 与面板焦点**（那两个是"这一句输入"和"界面瞬时状态"），传空串 —— 规则同源，剩下的只是输入不同；漂移护栏（逐行核对 `last_request.tail_block`）继续兜底。去重后仍建议动这块时跑 3~5 轮真机（单测保不住语气） |

> **RAG 的后续阶段**：目前只落地了 ①（回忆意图 + 摘要检索注入）。**向量检索已定不做**（理由见 §2.2）；「扩词表」还没定，需要时再规划 —— 别在文档里假装已有计划。

### 2.2 明确不做（不是欠账，别再提）

| 事项 | 决定 | 理由 |
|---|---|---|
| **代码签名** | 不做 | 作者是学生、软件不赚钱、无证书（OV 一年几百到几千元 + 资质审核）。改交付"可验证性"：源码公开 + SHA256SUMS + [安全自证四件套](../user/security/README.md) |
| **自动更新** | 不做 | 避免"静默更新"这类风险；升级靠手动下载新版本 |
| **多用户 / 权限系统** | 不做 | 单机单人，数据目录权限 = 你的账户权限 |
| **加密数据库** | 不做 | 有意选择：无密码、方便备份/迁移/直接查库。需要加密就套 BitLocker/VeraCrypt，而不是做"半吊子加密" |
| **章节版本历史 + diff** | 不做（2026-11-04 用户定） | 改章就是直接改。历史上做过「A+F 先做、C 单独一版」的规划，现在**明确不做**，界面里也没有留按钮 |
| **上帝视角扩写模式** | 不做 | 2026-10-20 用户明确放弃（"太麻烦"）。现有「旁白 / 对话」两态已够用；`messages.mode` 里的 `director` 值是历史遗留，不会再被写入 |
| **裸文本 = 元指令** | 不做 | 同上。元指令已由 `#标签` 承担；裸文本就是普通剧情，不再改造输入语法 |
| **蝴蝶效应预览** | 不做 | 同上。原设计是"改历史后对比新旧分支让用户选"，实现成本高；现有「设定版本 + 回滚」已能兜住误改 |
| **消息来源标记（「AI 生成占比」）** | 不做 | 原型里的「AI 生成占比」已**丢弃**：`messages` 没有来源列，而 AI 又是百分百生成，"占比"没有比较意义。真要算得给 `messages` 加来源列（人工改过 / 模型生成 / 手工插入）+ 回填全部老数据，**成本高于收益**；2026-10-30 用户定：不做，别再提 |
| **下载 / 启动 Ollama** | 不做 | 2026-10-31 用户定：软件只「检查服务在不在」+「把请求转过去」。装什么模型、显存怎么配、服务开没开，都是用户自己的事 —— 代管等于把"一个外部程序的生命周期"塞进我们的进程里，违背红线 1（不执行外部程序）|
| **模型列表发现 / 下拉选模型** | 不做 | 同上：模型名手填（`ollama list` 里那个），填错就报错。做发现要调 `/api/tags`、要处理"服务没开时列什么"、要给每种模型配默认参数 —— 收益小、耦合大 |
| **后台跨轮/跨天演进（B）与阶段推进建议（C）** | 不做（2026-11-13 用户定） | B 要把整天整段再跑一遍、还要去重；C 每次都要调模型 = 持续花钱。现有的「回复后静默跑单轮」已经够用（选项 A 已落地） |
| **外部安装的插件（含"给插件独立 webview"那一套）** | 不做（2026-11-10 用户定） | 插件与主窗口共享同一个 webview，`caps` 能力域只能挡住"手滑/越界"，挡不住恶意插件 —— 真要隔离就得给插件**独立 webview + 独立 capability**，那是另一个量级的工程（窗口管理 / 消息通道 / 生命周期 / 崩溃隔离），而收益只是"允许第三方装插件"。内置插件本来就是可信代码，`lazy()` 动态 import 的口子**保持关闭** |
| **「沉默协议」/ 记忆可审计**（证明"她记得但选择不说"） | 不做（2026-11-30 讨论定） | 这是**「当事人」视角**的需求：人在关系里永远拿不到对方的日志，只能靠"一致性"推断。本项目是**创作工具**，用户是作者 —— 作者问「她为什么没说」，要的是「提示词哪里写漏了」，现有能力（旁白自述 + `debug_requests` 完整提示词 + `PromptPoolCompare`）已经够用。另外"发过 ≠ 记得"：`debug_requests` 只能证明**信息送达**，证明不了模型**注意到**，更证明不了**有意不说**；要证意图只能让模型自报，那等于给"表演沉默"发执照。真正的「模糊 / 情绪偏差 / 主动遗忘」属于另一个项目，两个视角合在一个软件里会长成两不像 |
| **多线叙事 / 群像并行** | 不做（2026-11-30 讨论定） | 现在的时间线是**一条链 + 分支**。真「多线」要的是**时间可交叉、角色各有位置、信息不对称**（A 知道 B 不知道）；拿分支去模拟多线语义不对 —— 分支是"如果当初选了另一条"，不是"同时发生的另一处"。要做就是重写时间线，代价远超一个版本 |
| **回顾检索升级（向量 / 云端 RAG）** | 不做（2026-11-30 讨论定） | 现行规则检索（意图 + 摘要 + 关键词）虽土，但**可控、可解释、零成本**。向量检索解决的是"找得到"，不是"该不该用"；换来的是黑箱 + 每次 embed 都要花钱 + 一个外部依赖。真要做也先用本地 Ollama embedding，不碰云端 |

### 2.3 手机端（3.19.0）的遗留

| # | 事项 | 状态 / 下一步 |
|---|---|---|
| 1 | 只在**一台手机**上实测过（2026-12-15 ~ 16） | 其它机型未测。实测过的：打开故事 / 翻天、发消息 / 流式渲染、两边都能停止、取消后用户消息保留、桌面生成中手机只能停止、手机换天发（桌面跟着切）、跨故事发（手机看 B、电脑开 A → 成功，桥会把电脑切过去）、切后台回来重拉、断线提示、电脑在别天生成不串屏、敏感词被拦回填输入框、桌面删 / 改消息手机同步、换网（校园网 → 手机热点）地址自动刷新、重启后仍配对 |
| 2 | **电脑开 Windows 移动热点**（设计文档情况 A）没实测 | 地址探测是「默认路由优先」→ 电脑自己开热点、同时还连着别的网时会显示别的网段地址，得手动用 `192.168.137.1`（见 `design/手机连接设计与取舍.md` 情况 G） |
| 3 | ~~多分支故事的**天列表**观感~~ **已做（2026-12-18）**：`/m/api/story/{id}/nodes` 顺带返回 `branches`（id/name/color/fork_node_id…）→ 手机天列表**按分支分组**（主线一组，每条分支一组：分支色点 + 分支名 + 天数）；悬空分支 id 兜底成「分支」组不丢节点 | 分组头 `.bgrp` 用 `--text2` / 分支自带 `color`；分支节点不再打「分支」标（组头已经说明了） |
| 4 | ~~`delete_timeline_node`（删整天）不广播 `changed`~~ **已做（2026-12-18）**：删成功后 `notify_changed(&storyId, nodeId)`（E-UI-49 续） | — |
| 5 | ~~删除一组对话会按条广播多次 `changed`~~ **已做（2026-12-18）**：手机 `40-chat.js` 的 `changed` 加 120ms 去抖 → 只 reload 一次 | 桌面仍按条广播（没合并命令），手机端去抖合并 |
| 6 | 偶发"几秒"同步延迟 | 只出现过一次；之后复测广播 → 手机拉取约 14ms（`changed` 广播到 `GET messages`）。诊断日志在（`trace_ts` → 数据根 `logs/startup-trace.log`），未复现 |

---

## 三、仍然有效的设计决策

| # | 决策 | 结论 |
|---|---|---|
| D1 | 跨天历史策略 | 近三天用原文 + 更早用摘要；摘要走 C 路线（分层），先落 B 层（日摘要），再叠阶段摘要 |
| D2 | 时间流逝的表现 | 日历/时间线用**灰色区间条**表现"无事件"，**不生成空节点**；用户点区间才插入事件 |
| D3 | "近三天"的口径 | **按节点数**（当前节点 + 前 2 个 day 节点），不按自然日 |
| D4 | 摘要的三条铁律 | ①生成一次就固化，绝不每轮重算 ②只追加不回改 ③摘要属稳定前缀，进 system 的【前情提要】段 |
| D6 | 检查的两层分工 | 本地规则只查纯结构；语法/歧义/数值矛盾交给 AI。AI 只报三类，不得评价文笔与创意 |
| D7 | 分支的适用范围 | **只做手动分叉**，不自动分叉；主要面向"主线 + 第一层分支"，嵌套在数据层可用但界面表达有限 |
| D8 | AI 输出的执行边界 | AI 只输出文本/JSON 补丁，**不接入 tool calling**；补丁经白名单校验 + 二次确认 + 快照后才落库 |

---

## 四、怎么自己核对我说的是真的

```bash
# 前端逻辑测试
npm test

# Rust 单元测试（项数以实际输出为准；`#[ignore]` 的诊断/live 用例不在其中）
cd src-tauri && cargo test --lib

# 类型与构建
npx tsc --noEmit && npm run build

# 启动自检（应用打不开时先跑这个，项数看输出「结论」行）
scripts\selfcheck\selfcheck.cmd
```

> 数字以命令输出为准，本文不写死（这条本身是踩过坑换来的，见 [错误合集 E-DOC-01](错误合集.md)）。

---

### 2026-10-21 依赖同步（dependabot 14 个 PR 合入）

用户直接在 GitHub 上合了 dependabot 的 PR，本地同步并全量复验。

| 包 | 之前 → 之后 |
|---|---|
| `react-dom` | 19.3.0 → **19.3.1** |
| `vite` | 8.3.0 → **8.3.4** |
| `@tauri-apps/api` | 2.11.1 → **2.12.4** |
| `@tauri-apps/cli` | 2.11.5 → **2.12.3** |
| `@vitejs/plugin-react` | 6.1.1 → **6.1.2** |
| `tauri-plugin-dialog` | 2.7.3 → **2.8.3** |
| `tauri-plugin-log` | 2.9.2 → **2.10.1** |
| `tauri`（crate，lock 解析） | 2.11.6 → **2.12.4** |
| `actions/checkout` / `setup-node` | 5→7 / 4→7 |

**复验（全部通过）**：`tsc` 0 错 · `vite build` ✅ · 前端 53/53 · Rust 233 项 ·
`npm audit --omit=dev --audit-level=high` → **0 vulnerabilities** · 自检 14/14 · 文档 179 条链接 0 断链。
红线复查：`tauri_plugin_shell/fs/process`、`Command::new` 均 **0 命中**；capabilities 仍只有 `core:default` + `dialog:default`。

**顺带修掉一个自检误报**：`Tauri npm 包与 Rust crate 版本匹配` 原来读 `Cargo.toml` 的**声明最低版**
（`tauri = "2.11.6"`，caret 允许 2.12.x），dependabot 把 `Cargo.lock` 升到 2.12.4 后就拿 2.11 比 npm 的 2.12.4 → 误报 FAIL。
改为**优先读 `Cargo.lock` 的解析版本**，读不到才退回声明值。这类"拿声明当实际"的错在自检里最坑 —— 它会让你怀疑一个没坏的东西。

### 2026-10-21 记录：`tauri build` 被插件版本错配静默挡住

dependabot 把 Rust 侧 `tauri-plugin-dialog` 升到 **2.8.3**，但 npm 侧 `@tauri-apps/plugin-dialog`
还停在 **2.7.3**。结果：

* 单元测试 **235 项全绿**
* `vite build` **通过**
* 自检（当时的 14 项）**全绿**
* 但 **`tauri build` 直接退出码 1**：`Found version mismatched Tauri packages`
  —— 也就是"能测、能编、但打不出安装包"

**修法两步**：
1. `package.json` 把 `@tauri-apps/plugin-dialog` 提到 `^2.8.3`，与 crate 对齐（install 后 MSI 3.3.0 正常产出，8.54 MB）；
2. 自检新增第 15 项「**Tauri 插件版本一致（Rust vs npm）**」：遍历 `Cargo.lock` 里所有
   `tauri-plugin-*`，与 `node_modules/@tauri-apps/plugin-*` 的 major.minor 比对（前端没装的跳过）。

**教训**：CI 里的 `npm audit` / `cargo-deny` / 单元测试**都不会**发现这类错配，
因为它是"两个生态的版本配对"问题，只有真正跑打包才会暴露。自检里补上这一项，是为了让它在
**打包之前**就响。

### 2026-10-21 追加：世界观「🎒 物品库」（v3.4，未升版本号）

用户要的不是"世界书"（触发式注入），而是**在世界观设定里加物品库**，放"出现的勤的东西"。

| 项 | 决定 |
|---|---|
| 实现方式 | **复用 `world_settings`**，新增分类 `物品`（不建独立表：物品和术语是同一种东西，独立表要第二套 CRUD/分支复制/检查）|
| 字段 | 物品名 + 说明 + 别名（与术语同构）|
| 提示词 | **全量注入**，一行一条：`- 物品「怀表」：B 送的，走时慢三分钟（别名：旧表）` |
| 回顾召回 | **纳入**（与地理/术语/势力同等实体权重）|
| 检查 | 自动覆盖（`check.rs` 的通用规则：空名 / 重名 / 空说明）|
| UI | 世界观设定 → `🎒 物品库` 页签，**带搜索框**（预期几十~上百条）|
| 不做 | 持有人关联、数量/状态、触发式注入 |

**顺手修掉一个隐患**：`plain`（「设定条目」页签的数据源）原来只排除了 地理/势力/势力关系/术语，
新增 `物品` 后会**同时出现在两个页签** → 已把 `物品` 加入排除列表。

### 2026-10-21 修：回顾检测不到新加的物品（两个 bug + 一处权重设计问题）

用户实测：世界观里加了物品「rtx显卡」（**别名**「显卡」），第 4 天的日摘要里确实有「显卡」，
但「🔍 回顾试算」检测不到。

**真实数据摆在这里**：

```
world_settings: key='rtx显卡', category='物品', meta_json={"aliases":"显卡"}
timeline_nodes: 第 4 天 day_summary 含「显卡」✅
```

| # | Bug | 后果 |
|---|---|---|
| ① | `recall::explain`（试算用的那份）**自己复制了一份词典查询，且 category 列表没有 '物品'** | 试算面板里物品完全不存在 |
| ② | 两份词典都只取 `key`，**不解析 `meta_json.aliases`** | 用户输「显卡」（别名）永远匹配不上 |
| ③ | `entity` 权重 12 < `min_score` 20 | 就算命中也 `picked=false` —— "检测得到却带不出来" |

**修法**：

1. 把词典构建合并成**唯一实现** `push_world_terms(pool, branch, &mut lexicon)`，
   `search` 与 `explain` 都调它 —— 根治"改一处漏一处"（这正是 ① 的成因）；
2. 加 `split_aliases(meta_json)` 解析别名（中英文逗号 / 顿号 / 分号；**单字别名丢弃**，
   因为单字误命中率太高），名称与别名一起进词典；
3. `entity` 权重 12 → **20**（与标签词同档）。理由：用户点名一个专有名词、
   且它真的出现在那天摘要里，是**最强信号**，不该比"日常标签词"还低。

**真实数据验证**（`cargo test --lib diag_explain_alias -- --ignored`，只读副本）：

```
=== explain("显卡") ===
第 4 天    score=   22 picked=true  理由=含「显卡」
第 2 天    score=    0 picked=false
第 3 天    score=    0 picked=false
第 5 天    score=    0 picked=false 理由=这天没有日摘要 —— 自动检索看不到它（手动选择不受限）
```

**测试**：`split_aliases_handles_separators` / `split_aliases_skips_empty_and_single_char` /
`single_entity_hit_reaches_min_score`（回归锁：实体单命中必须过门槛）。

**教训**：同一段逻辑复制两份，早晚会漂移。词典构建、提示词渲染这类"两处都要用"的东西，
必须抽成一个函数，否则一定出现"界面上有、试算里没有"。

### 2026-10-21 开发者工具（v3.4，未升版本号）

用户要求：**只给作者用**、**只碰测试数据**、**不调模型** —— 工具是用来
"防止 AI 的输出达不到预期"，所以它喂的是**伪造的 AI 输出**，撞的是**真实的接收管线**。

| 项 | 决定 |
|---|---|
| 入口 | 侧栏「合规与责任」下面，一级入口（不需要先进故事）；`import.meta.env.DEV` 门禁 |
| 后端 | `/src-tauri/src/dev.rs`，每条命令在 `debug_assertions = false` 时返回「仅存在于开发构建」 |
| 数据边界 | 每条命令先 `assert_test_story()`：**标题必须以「测试」开头**；真实故事一律拒绝 |
| 测试故事 | `测试0`、`测试1`…取**最小未用编号**（删掉 测试1 后下次还叫 测试1） |
| 沙箱 | 就是这些测试故事自己的 `story.db`；快照按故事分（`setting_snapshots`）|

**页签与能力**

| 页签 | 内容 |
|---|---|
| 🔧 概览 | 构建类型 / 数据根 / 下一个测试故事名 / 测试故事列表 / 新建 |
| 💉 数据注入 | 三条管线：日摘要 → `day_summary`；回复评估 → `reply_evaluations`；静默提案 → `validate_patch` → `pending`。每条都有「试运行（不落地）」与「真落地（先打快照）」，可回滚 |
| 🩺 数据体检 | `PRAGMA integrity_check` + 各表行数 + 悬空关系 / 孤儿消息 / 分支孤儿 / 重名 / 有剧情无摘要 / 临时快照堆积。**只报告 + 给修复 SQL 预览，绝不自动改** |
| 🌱 样例数据 | 一键造：角色（含过去/动机/目的/对话示例/行为准则）+ 相邻关系 + 地理/势力/术语/物品 + 若干天剧情与摘要；重复调用往后追加 |
| 📦 诊断包 | 导出到 `temp_root/diag-<时间戳>/`：README / schema.sql / tables/*.csv / config.json / prompts.jsonl / health.json。**不脱敏**（用户要求），不含 API Key |

**提示词增强（在「生成参数 → Prompt 预览」里，纯前端）**

* 📋 复制整段（system + 历史 + 尾部块 + 本次输入）
* ⬇ 导出 .txt（Blob 下载，不经后端）
* 选一条历史请求做**行级 diff**：`src/lib/diff.ts`（朴素 LCS，O(n·m)，提示词几百行毫秒级），7 条单测

**顺手做的重构**

* `evaluate::apply_eval_response` 从 `evaluate_message` 里抽出（解析+落地与 HTTP 调用解耦，
  否则无法注入也无法单测）
* `evolution::insert_proposal` → `pub(crate)`
* **`ViewName` 单源化**：原来 **12 个文件**各写一份同样的视图名 union（加一个视图要改 12 处），
  收拢到 `types.ts` 的 `AppView`，其余 `export type ViewName = AppView;` 转出，外部 import 不变

**踩坑记录**

1. `npm run tauri dev` 报 WebView2 `0x800700AA`（资源在使用中）。真因不是"抢 profile"，
   而是这台机器上 `%LOCALAPPDATA%\com.guchenxi.story-weaver\` **不允许新建子目录**（os error 5）
   → dev 的 profile 建不出来 → 回落默认 → ERROR_BUSY。改用 `paths::temp_root()`（自带可写探测链）。
2. 种子数据里世界条目说明用了中文引号套英文引号 → Rust 字符串提前结束 → 编译错。
3. `dev_health_check` 抽成 impl 函数时多留了一个 `}`（cfg 块的收尾），编译报 "unexpected closing delimiter"。

**验证**：Rust **250 项** · 前端 **60 项**（+7 diff）· tsc 0 · vite build ✅ · release 包无「开发者工具」字样

### 2026-10-22 记录：为「插件板块」与「时间线可视化」留的缝

用户说明了两件**以后要做、现在不做**的事，这里记下来，避免以后又讨论一遍。

#### ① 插件：只做内置插件（用户已定）

**现在留下的缝**：`hooks/usePlugins.ts` —— 把"一个插件的运行期状态与动作"收成一个 hook
（立绘生成通道那 200 行就从 App.tsx 搬进了它）。以后每加一个内置插件，就多一个
`useXxxPlugin()` + 一行调用，**App.tsx 不再堆 state**。

- ~~没有做"插件声明式 API"~~ **已做（2026-10-24，见下面 v3.5.7 段）**：契约在 `src/plugins/types.ts`，能力声明 `caps` 是数据，页面按它渲染控件；
- ~~注册表仍是 `constants.ts` 的 `PLUGIN_REGISTRY`~~ 已迁到 `src/plugins/registry.tsx` 的 `BUILTIN_PLUGINS`；
- 已知约定：生成结果**一律烧录 AI 标识**（法规要求，界面不提供开关）。

#### ② 时间线可视化：将来是**替换**，不是新增第四种视图（用户已定）

- 用户会做"带连线的可视化"，并且**要能多分支并排**；
- 现在的"时间维竖轨"（`App.tsx` 里 `renderTimelineTrack`，约 228 行）将来会被**替换掉**；
- 但**技术选型与交互标准还没定**（用户明确：现在只有画面，等有了标准再动）。

**因此现在不拆这一块** —— 拆成组件也是白拆，将来整块重写。
等标准定了，直接按新布局重写；那时才值得把"布局计算（节点/边）"与"渲染"分开。

> 什么时候回来做：用户能描述清楚"连线怎么画、分支怎么并排、用什么技术"之后。

### 2026-10-24 时间线可视化 + 表演标签 + 剧情页固定头部 + App 拆分（**v3.6.0**）

**一句话**：这一天的活几乎都在"看得见"上 —— 时间线从"列表 / 树"换成**段框树 + 逐日**，
右侧角色卡能读出**表演**，剧情页头部彻底不滚；顺手把 `App.tsx` 从 1619 压到 1248。

| 项 | 内容 |
|---|---|
| **时间线可视化** | `TimelineTree` 段框树（段框 / 逐日、展开集合内聚、错误边界）；分叉判定加 `branches.fork_node_id`（嵌套子分支不被父段吞掉）；断链节点"主线并末段 / 分支挂分叉点"，一个不丢；「列表」视图删掉，默认视图改段框 |
| **表演标签** | `perform.rs` 词表（情绪 41 个 / 6 组、动作 72 个 / 6 组）+ 显式/静默两个入口 + 三个落点；见 [SPEC §4.11](SPEC.md) |
| **剧情页** | 固定头部 `createPortal` 到滚动容器**外面**（sticky 只是贴顶，仍会随内容上移）；「天数药丸」横向滑动、进对话区/切分支滚到末尾；提示条独立到标题行下（带 ✕）；左右边距 24 → 14 |
| **数据层** | 删节点前把子节点重接到**祖父** + 启动 `repair_dangling_parents()` 自愈；新节点归属**界面优先**；前端点别的分支的节点会跟着切分支；空分支的新天落在自己的分叉点 |
| **App 拆分** | A 步 4 个 hook（`useTempFiles` / `useAppSettings` / `usePortraits` / `useStoryInputPrefs`）+ B 步 props 收成带类型的对象；守卫上限 1650 → **1300** |
| **小修** | 角色卡「动作」重复（`lib/chars.ts` `statusText`）；关键记忆 Markdown 漏符号（`lib/memory.ts`）；`ai.constraints` 键名双写收进 hook；`as any` / `as never` 全仓清零 |

**后续补丁 `2be067f`**：补回「⏳ 插入事件」入口（空白期判定抽成 `lib/timelineDates.ts::pickGap()`，6 项测试）；
删掉成为死代码的 `lib/timelineTree.ts` 与它的 8 项测试；清掉 `nodeDateDisplay` / `branchScopedNodes` / `setDirectors` 三处悬空导出。

#### 同日第二段：插件统一化（v3.5.7，`2f685fd` → `91ce675`）

| 期 | 内容 |
|---|---|
| **P1 契约层** | `plugins.tsx`（568 行）拆成 `plugins/types.ts`（契约）/ `config.ts`（键名 + 历史键映射）/ `host.ts`（`PluginHostData`）/ `PluginCard.tsx`（只排版）/ `registry.tsx`（`BUILTIN_PLUGINS`）+ `builtin/<id>/`；`plugins.tsx` 留 49 行再导出壳过渡。**关键契约选择**：`renderPanel(hostData)` 而不是 `panel: ComponentType` —— 否则各面板 props 不同，宿主只能 `as never` 硬塞 |
| **P2 零 id 分支** | `PluginsPage` 从 8 处 `d.id === "evaluate" / "portrait-gen"` 改成**纯遍历注册表**；徽标 / 手动运行 / 开关提示 / 面板全部由插件自己提供（`badges` / `run` / `toggleMessage` / `renderPanel`）；插件 id 字符串只出现在 `src/plugins/` 里 |
| **P3 文档 + 模板** | [PLUGINS.md](PLUGINS.md)（三步加插件 / 宿主数据 / 配置 / 测试要求 / 安全边界 / 守卫）；`src/plugins/_template/` 刻意放在 `src/` 下 —— `tsc` 一直编译它，模板不会腐烂 |
| **UI 收敛** | 「AI 生成立绘」三处旧入口删掉（角色详情卡 / 素材页头 / 生成参数页占位），统一走「插件 → 立绘生成」面板；素材详情「🔁 重出这张」保留（对已有素材重生成，语义不同）|

**守卫 +3**（Rust 297）：`plugins_page_must_not_branch_by_id`（页面不许按 id 分支、不许用旧 `PLUGIN_REGISTRY`）、
`plugin_template_must_not_be_registered`（模板不许进注册表）、`plugin_docs_must_explain_the_three_steps`（PLUGINS 必须写清三步）。

**验证**：Rust **317** 项（297 跑 + 20 ignored）· 前端 109 项 · `tsc` 0 错 · `vite build` ✅ · `App.tsx` 1250 → **1248**。

**没做的**：版本号未升（P4 用户决定不做）；发布打包与 push 由用户自己来。

### 2026-10-25 导演指令闸门 + 反馈分级 + 立绘表情差分/分组（**v3.7.0**）

**一句话**：这一天都在"别让界面说假话" —— 导演指令从"建议"变成**有闸门的硬约束**，
所有反馈分成三级各归其位；立绘从"一角色一卡"变成**一个角色 × N 个表情 × N 个组**。

| 项 | 内容 |
|---|---|
| **导演指令闸门** | 新 `lib/directorGate.ts`：关系强度为 **0**（AI→我）时**不让写导演指令**并给出原因；双向关系反向的 0 也算；**没有关系记录则放行**（不能因为没数据就把人锁死）。同时改提示词口径（`relations.rs::director_legend()`）：导演指令 = **必须达成 + 必须付代价 + 不得白给**，强度 0 兜底 —— 之前写成"可以要求"，模型当成建议 |
| **反馈分级 T1/T2/T3** | T1 全局 toast（`src/toast.tsx`，右下角、3.2s/错误 6s、点一下关）／T2 控件就地小字／T3 剧情区浮层（6s 自动淡出：5.4s 起渐变 0.6s）。原先插件报错串到**对话区**（`usePlugins` 拿的是 `setMsg`），现在走 toast —— 插件配置错误不该出现在剧情里 |
| **自绘确认框** | 原生 `window.confirm` 弹的是 `tauri.localhost` 的浅色系统框（贴顶、跟系统配色），全部换成 `src/confirm.tsx`：460px 居中、Esc/点遮罩取消、焦点默认在「取消」、**Enter 不全局确认**。配静态守卫 `tests/noNativeConfirm.test.cjs` 挡住"下次图省事又写一句原生调用" |
| **构建守卫** | 新 `scripts/sync-run.mjs`（`npm run sync:run`）：前端 → **带 `--features custom-protocol`** 编 exe → 查构建输出里**没有** `rustc-cfg=dev` → 复制到运行目录并核 sha256。E-BOOT-03 当天**复发**过一次（手搓 `cargo build --release` 漏特性 → 白屏） |
| **立绘生成修复** | `resolved_seed()`：原来 `unwrap_or(-1)`，硅基流动直接 400 `seed: Must be greater than or equal to 0`；云通道配置块补回（P1 拆插件时丢了）；`response_path` **按通道分开**（`openai_response_path`）；空占位符**整键丢弃**；OpenAI 通道只留 base_url/model/key（自定义通道才显示 body 模板等） |
| **表情差分** | 差分名 = 立绘标签里**第一个非系统标签**（`AI生成` 不算，`lib/portraitVariants.ts`）。导演监视器改成**一角色一张卡**（此前按立绘渲染，玩家看着像"角色重复了"），卡上 `1/N 表情名` 轮换；素材详情 1:1 预览 + 1–4 倍缩放 + 拖动 |
| **分组多归属** | 「角色组」由 `bound_character` **派生**（不落库），自定义组靠 `group_name` 逗号串；同一张立绘可**同时属于多个组**——是索引不是拷贝。`lib/portraitGroups.ts` + `portrait_group_remove`（可摘掉单个组） |
| **删掉的假控件** | 立绘版本历史（`portrait_versions` 表启动时 `DROP`）、主色卡、列表视图、已定稿徽章、"透明底 PNG"标签、4 个预览按钮、两枚假筛选 chips —— 判据统一：**没有消费者就别留着"看起来能用"** |
| **守卫 +3** | `portraits_queries_never_use_select_star`（`SELECT *` 撞上列序变化 = 运行期解码错，当天真踩过：`column 11: TEXT not compatible with INTEGER`）、`sync_run_guard_still_checks_the_dev_flag`、`tests/noNativeConfirm.test.cjs`；新增前端用例 `directorGate` 11 / `portraitVariants` 8 / `portraitGroups` 5 / `noNativeConfirm` 3 |

**验证**：Rust **325** 项（305 跑 + 20 ignored）· 前端 **136** 项 · `tsc` 0 错 · `npm run doclinks` 0 断链（份数/条数以命令输出为准）·
`sync:run` 产出的 exe = **3.7.0** · 22.68 MB · `sha256 215ef645…`。

**发布**：**v3.7.0 已发布（2026-10-25）** —— MSI 8.70 MB（9,125,888 字节）/
便携 zip 7.38 MB（7,743,943 字节），哈希见 [releases/v3.7.0.md](../user/releases/v3.7.0.md)。
发布前的打包实测：本次构建窗口内无 `cargo:rustc-cfg=dev`、MSI 解包只有 `app.exe` + `app_lib.dll`、
单 exe 拷到空目录可独立启动。

**没做的**：`App.tsx` **1223 行**（2026-10-28 实测）仍在往 1300 上限靠，只剩 77 行余量；但没有驱动需求就不动。

### 2026-10-26 删掉「🎨 立绘参数」页签（**v3.8.0**）

**一句话**：先数它的消费者 —— 5 个区块里只有 1 个是真的，按"没有消费者就别留着"整页删掉。

| 项 | 内容 |
|---|---|
| **判定依据** | 保存走 `portrait_update_params`，唯一的读取方是素材详情「🔁 重出这张」（`PortraitPage.tsx` → `openGenPanel` 预填）；**模型名**不进预填（`regenFromPortrait` 不带 `model`）；「参考图锁定」后端**没有** img2img（全库 `init_image` 0 命中，`base_portrait_id` 只写 `derived_from`）；「尺寸与比例」只读，且 `ratio` 后端已是 `w×h`，前端再拼一次 → 显示重复；「未开放的 5 项」是诚实占位但同页无入口 |
| **删掉什么** | 页签本身 + 参数对象下拉 + 三栏表单（模型与采样 / 提示词与一致性 / 预览）+「未开放」折叠区；只为它存在的状态一并移除：`pParamId` / `setPParamId` / `pParamForm` / `setPParamForm` / `ParamForm` / `EMPTY_PARAM_FORM`（`usePortraits.ts`）。`ParamsPage.tsx` 561 → **465** 行 |
| **保留什么** | 立绘参数编辑与「重出这张」仍是 `PortraitPage` 详情（同一命令，现在只有这一个入口）；模型名仍可在「插件 → 立绘生成」面板单次指定 |
| **验证** | `tsc --noEmit` 0 错 · 前端 **136** 项通过 · `cargo test --lib frontend_guard` **11** 项全过（`ParamsPage` 行数下限 380，实际 465）|

**说明**：这个删除跟着 **v3.8.0** 一起发（3.7.0 的安装包里该页签还在，发布说明 [releases/v3.7.0.md](../user/releases/v3.7.0.md) 描述的是那份产物，不要回改）。
### 2026-10-26 修「⚠ 冲突检测」的 3 个假冲突 + 1 条死规则（**v3.8.0**）

**起因**：用户贴图问「这个当时不是做好了吗，怎么改回去了」。查证结论是 **没有改回去** ——
`git show 1f19a3b:src-tauri/src/world.rs`（v1.7 第一个提交）与被改前**逐行同构**：只查 `category='地理'` 的坐标。
README V1.6 那句「G 冲突检测（同 key 多表述 + 空态/骨架）」是**文档宣称**，代码从来没有（[E-DOC-03](错误合集.md) 的又一例）。

| 问题 | 后果 | 修法 |
|---|---|---|
| **没有分支过滤** | 建分支会整份复制 `world_settings`，同一地点在主线和分支各一份 → 报成「两个地点抢坐标」（截图里的夏家老宅 #21/#26）| 改走 `list_world_settings_in(pool, current_branch)`，与列表同一个分支口子 |
| **没填坐标 → 检测跳过**（第一版修法反而错了） | 界面的图钉是 `Number(m.x \|\| 50)` 画的：没填坐标的地点**显示**在 (50,50)。检测却跳过它们 → 用户实测「测试1 两个地点都在 50.50，检测没报」| 读的一侧**缺坐标按 (50,50)**（与图钉一致，数字/字符串都认），面板提示「另有 N 个没填坐标，按默认 (50,50) 参与检测」；写的一侧（新建/编辑）**给「地理」补 `x/y=50`**，让数据和界面同口径 |
| **同坐标只取前两个** | 3 个地点只报 1 对，第三个静默丢 | 两两全报（N·(N-1)/2）+ 固定排序（HashMap 顺序不稳定）|
| **「暂时忽略」只弹提示** | 冲突不消失，纯假按钮 | 本次会话内隐藏（可「全部恢复」），tooltip 写明「不删数据」|
| **「保留左侧/右侧」传整个标题** | 确认框看不出在删哪条 | 传对侧的 `right_label / left_label` |
| **「🔍 检查」的坐标规则读 `map_x/map_y`** | 界面写的是 `x/y`，这条规则**从未触发**（死规则，E-UI-14）| 改成 `x/y` |

**验证**：Rust **334** 项（314 常规 + 20 ignored；`world` 16 → **25**）· 前端 **136** 项 · `tsc` 0 错 · `frontend_guard` 11 项全过。

**没做的**：设定条目的重名 / 空值 / 术语重复**没有**并进这个 tab —— 仍在「🔍 检查」里（本地规则 + AI）；
「暂时忽略」不落库（重开页面会恢复）。

### 2026-10-26 天数药丸条：分支只显示到分叉点为止（**v3.8.0**）

**症状**（用户截图）：从第 6 天分叉出分支后，药丸条是「… 第 16 天 第 17 天 第 7 天 第 8 天」——
主线 16/17 天跟这条分支毫无关系，还排在分支前面，看得人一头雾水。

**根因**：`DayStrip` 的过滤写成了 `branchId === null || branchId === 当前分支` ——
**把「主线」当成了「共享历史」的同义词**。共享历史只是「分叉点及之前」那一段；
分叉之后主线自己往下写的天，属于**另一条时间线**。

**修法**：改用 `lib/branchView.ts::branchPathIds`（本分支自己的节点 ∪ 从分叉点沿父链上溯的那串），
和时间维其它地方同一套口径。

**真机核对**（dev 数据 `projects/4`，5 条分支）：「从6分支」= 主 1~6 + 分支 7、8、9、10；
「从7分支」= 主 1~7 + 分支 8~11；嵌套分支同样只带自己的父链。不再出现 16/17。

**验证**：前端 **137** 项（`dayStrip` 4 → 5）· `tsc` 0 错 · `vite build` 通过。

### 2026-10-26 「新建分支」的分叉节点下拉：按分支分组（**v3.8.0**）

**症状**（用户截图）：下拉里是一张平铺清单 ——「第 7 天」「第 7 天（分支内）」「第 8 天（分支内）」…
存在多条分支时，好几个「第 N 天（分支内）」长得一模一样，选的时候根本不知道是哪条线上的那天。

**根因**：选项标签只印了 `date_label` + 死板的「（分支内）」，**没有带分支身份**；
而且所有分支的天按节点插入顺序交错排列。

**修法**：新增纯函数 `lib/branchView.ts::forkPickerGroups` —— 主线一组、每条分支一组（组名 = 分支名），
组内按 `sort_order` 排；无节点的组不出现；分支记录已不在的节点归「未知分支」不丢。
下拉改用 `<optgroup>` 渲染，选项标签回归干净的「第 N 天」（插曲带 🎭）。

**真机核对**（dev 数据 `projects/4`）：主线 1~17 一组；「从6分支」7~10；「从7分支」8~11；
两条嵌套分支各自一组 —— 一眼能看出「这条分支从哪天开始」。

**验证**：前端 **140** 项（`branchView` 6 → 9）· `tsc` 0 错 · `vite build` 通过。

### 2026-10-26 分叉节点下拉改成自绘：固定向下展开 + 紧凑盒子（**v3.8.0**）

**为什么不用原生 `<select>`**：弹窗靠页面下方，原生下拉会被系统判成「下方空间不够」而**向上弹**，
刚填的分支名被挡住（用户要求固定向下展开）；原生控件的盒子高度跟系统行高走（约 34px），也压不下去。

**做法**：新组件 `views/ForkNodePicker.tsx` —— 触发盒 **28px**、列表最高 **220px** 可滚、
组名 + 分支色点、打开时把选中项滚进可视区、Esc / 点外面关闭、点某项即选中并收起。
业务状态仍在 `branchDialog.forkNodeId`，组件只负责"选一个 id"。

**验证**：`tsc` 0 错 · 前端 140 项 · `vite build` 通过（组件不在单测范围，交互靠手测）。

### 2026-10-26 故事卡片的「前史」撑破卡片（**v3.8.0**）

**症状**：给故事补写很长的前史后，卡片上那一行会**一直往右长**，冲出卡片、压到列表容器外面，
而 `text-overflow: ellipsis` 看着像是写了却没生效。

**根因**：典型的 flex 陷阱 —— 卡片是 `display:flex`，左栏是 flex 子项但**没写 `min-width: 0`**，
flex 子项的默认 `min-width: auto` 等于内容最小宽度；配合 `white-space: nowrap`，
它就"撑到内容那么宽"，`ellipsis` 永远没有收缩空间。

**修法**：左栏 `flex: 1; minWidth: 0`；前史本身做成**限宽的单行小框**（虚线/实线边框 + `ellipsis` + `title` 悬停看全文）；
标题行、元信息行同样单行省略；卡片加 `overflow: hidden` 兜底。

**验证**：`tsc` 0 错 · 前端 140 项 · `vite build` 通过（纯样式，无单测）。

### 2026-10-26 「新建故事」的前史输入框：宽度自适应 + 加高 60px（**v3.8.0**）

**症状**：新建故事表单里，前史输入框又窄又矮 —— 标签「前史（可选）」和它挤在同一行，
框只有默认 `cols≈20` 那么宽，写两行就得滚。

**根因**：`<textarea>` 既没写宽度也没写 `display`，保持 inline-block 默认宽度（`cols` 属性决定），
于是和前面的 `<label>` 一起排在一行里；它又不在上面的 120px/1fr 网格里，没有"整行"可言。

**修法**：标签 `display: block` + 上间距 12/下间距 6；文本域 `display: block; width: 100%; box-sizing: border-box`，
高度 `minHeight: 122`（原来是 `rows={3}`，约 61px，+60px），`resize: vertical` 保留手动拉伸。

**验证**：`tsc` 0 错 · `vite build` 通过（纯样式）。

### 2026-10-26 关键记忆：正文改「本轮对话」，并修掉它从来没进过提示词（**v3.8.0**）

**两个问题（用户实测）**：
  ① 记忆正文从上一轮 AI 的半句话开始（截图：`…”（杯子搁回桌上…）[用户] 我爱你 [AI] …`），
     看不出是谁对谁说了什么；
  ② 界面提示「已记下关键记忆：表白」，但 Prompt 预览里**根本没有【关键记忆】段**。

**根因**：
  ① 采集时把**整段**（该节点最多 6 条消息）喂给 `excerpt`，取「命中词 ±80 字」的窗口；
  ② `build_tail_block` 的实参 `memory_block` 与 `focus_examples` **传反了** —— 两个都是 `&str`，编译期不报错。
     于是【关键记忆】拿到空串（永不出现），【示例对话】拿到记忆正文。

**修法**：
  ① `evolution::memory_round` 只取「最后一条用户消息 + 它之后的 AI 回复」（每条截 400 字），
     `capture_first_events` 直接把这一轮原样落盘（不再取窗口）；删掉已无调用的 `excerpt`；
  ② 实参换回 `focus_examples, memory_block` 的正确顺序。

**验证**：Rust **341** 项（321 + 20 ignored；`evolution` 31 → **36**、`generate_stream` 37 → **38**、`memory` 7 → **8**）·
新增测试：取轮 5 条、正文整轮 1 条、尾部块串位 1 条。

**没做的**：已经写坏的那条记忆**不会自动重写**（旧文件里还是 ±80 字窗口的正文），
用户可在「关键记忆」面板里编辑正文，或删掉后等下一次同类事件重记。

### 2026-10-26 关键记忆改「态度打分 + 累计一张卡」（**v3.8.0**）

**起因**：用户看完记忆卡后问「AI 拒绝了，这需要记吗？被拒多次不该每条都写吧」。
讨论后的方案（用户拍板）：

| 决策 | 内容 |
|---|---|
| 判定方式 | **只给这一轮 AI 的回复打分**，不再用 4 个拒绝词做布尔判断 |
| 打分规则 | 强/中/弱三档拒绝为正、接受为负；**负向优先**（「我不喜欢你」不会被判成接受）；**标点算短语的一部分**（「别。」才是拒绝，「别忘了带伞」不算）；`|分| ≥ 2` 才算有判定，否则「未定」 |
| 多次表白 | **同一张卡累计**：`attempts` 次数一直加，`stance` 记被拒/被接受，`reasons` 只留前 3（权重×次数） |
| 后来接受 | **同一张卡改判**（不新开一条），已接受的卡不会被后来的拒绝翻回去 |
| 正文 | 只留**最近一次**的用户消息 + AI 回复；更早的交给「🔍 回顾」 |
| 范围 | 只对「表白」这样做；承诺 / 牺牲 / 背叛仍按"每种只记第一次" |

**文件格式**：front matter 增加 `attempts` / `refusals` / `stance` / `score` / `reasons`（JSON 一行），
正文第一段就是给提示词用的摘要（`render_block` 不用改）。

**验证**：Rust **348** 项（328 + 20 ignored；`memory` 8 → **15**）·
新增 `memory/attitude.rs` 打分器 + 5 条打分测试 + 2 条累计/改判测试。

**第二轮（同日，用户实测打脸第一版）**：三段真实拒绝回复（「别说了。」「这种话，我不接。」／「说多了，就不算数了。」／
「我哪句话是同意。」「你一个人在说。」）第一版全判成「未定」。修法：
  ① **只扫台词**（`「」`/`“”`），旁白里的「她没应声」不再影响判定；
  ② **短台词兜底**：≤24 字且含「不/没/别」算一条弱拒绝（词表补不全的正解）；
  ③ 词表补「别说了 / 我不接 / 不算数 / 我哪句话是同意 / 你一个人」等"只能是拒绝"的说法；
  ④ 「短句否定」只参与打分，不作为给模型的理由。

**第三轮（同日，用户继续实测）**：`「你认错人了。」「这种话，别在我这儿放。」` 仍被判「未定」，
而且**旧卡写着「态度未判定」时模型会越演越软**（"软接受"）。修法：
  ① 新增「否认前提」档（认错人 / 误会 / 想多了 / 开玩笑）；
  ② 注入时对**旧卡**用正文重算态度（只改措辞，不改文件）；
  ③ 有被拒表白时，块尾补一句「被拒绝 ≠ 关系确立」—— 这是"软接受"的直接解药；
  ④ 表白卡在提示词里单独拼一行（天数 · 表白：被拒绝（共 N 次）；对方理由：…），不再拿正文摘要凑。

**已知遗留**：`analyze.rs` 的 `ACCEPTANCE` 里仍混着「我们在一起吧」（影响关系提案，不影响记忆）；
**关系强度没接进打分**（capture 在关系加载之前跑）—— 目前靠台词本身判断，必要时下一版把"强度 0"作为先验。
**编辑过的消息不会重跑分析**：用户改了 AI 回复，记忆卡不会跟着变（要更新得删卡重记）。

**第四轮（同日，换路线：不再猜自然语言）**：又出现「你这算什么。」「刚还念数字呢。」这类说法。
用户拍板改成**协议**：
  ① 本轮用户输入命中表白/承诺时（`evolution::stance_marker_kind`），尾部块末尾注入一段
     「请在**最后一行**原样输出 `〔态度:接受〕` 或 `〔态度:拒绝〕`」——**只给两个例子照抄，不讲 JSON**；
  ② 记忆判定优先级改为 **标记 > 台词打分 > 未定**；
  ③ 标记在剧情区 / 编辑框 / 导出里剥掉（`parse.ts` / `memory::strip_marker`），**存库保留**（记忆要读）。
     注意剧情气泡有**两条渲染分支**（纯文本 / `parseScriptBlocks`），第一版只剥了一条，气泡里漏出来过；
     另外协议判定时往往"没有可引用的理由"，摘要里不许留空壳「对方理由：」，首次被拒的 `refusals` 也要算 1；
  ④ 「承诺」先走同一条协议，为后面"承诺有没有兑现"留口子（加标记种类即可，不改结构）。

**验证**：Rust **362** 项（342 + 20 ignored；`memory` 22 → **27**）· 前端 **143** 项（`parse` 40 → 43）。

**补充（同日）**：协议判定没有"词级理由"可写，卡片里出现过「（累计被拒 0 次）。对方理由：」这种空壳 ——
  ① 首次被拒的 `refusals` 补成 1；② 没有理由时**改用「她的原话」**（AI 回复里前 1–2 句台词，截 60 字），
  比词表更可信；③ 三者优先级：词级理由 → 她的原话 → 只报次数。
**发布**：**v3.8.0 已发布（2026-10-26）** —— MSI **9,211,904 字节**（8.79 MB）/ 便携 zip **7,828,777 字节**（7.47 MB），
哈希见 [releases/v3.8.0.md](../user/releases/v3.8.0.md)（`SHA256SUMS-3.8.0.txt` 199 字节，两份产物的 sha256 已逐字符核对）。
构建方式：`npm run tauri build`（带 `custom-protocol`，产物即打包版）。

### 2026-10-27 导演代价：开挂要结账（**v3.9.0**）

**一句话**：导演指令从"免费的强制推进"变成**记账的开挂** —— 用一次，AI 要在回复最后一行交代"她凭什么松口"，
软件按类型自己算分；账记在 `director_costs`（带 `branch_id`，分支隔离），攒到 60 分就锁住导演指令，
账本里逐条「撤销 / 赦免」。

| 项 | 内容 |
|---|---|
| **协议行** | `〔导演代价〕类型：理由` —— 只认**最后一行、整行、理由 ≤ 32 字**，全角/半角冒号都收；**表外类型 = 0 分**（不记账，只把协议行从正文里删掉）|
| **分值表** | `director.rs::COST_KINDS`：交换 5 / 条件 10 / 时限 15 / 压力 20 / 心软 25 / 白给 30（单次上限 = 30）。**提示词里只有类型与口径，没有数字**：模型不碰数字、也不给 JSON |
| **一轮只结一次账** | 模板收据与关键词兜底各至多一条，**取更重的那一笔**（`settle`）；0 分不入账 |
| **注入** | 尾部块在【导演指令】之后补【导演代价】段，**只在用了导演指令的那一轮出现**（平时每轮都要求 = 协议行写进所有回复）|
| **新表 + 隔离** | `director_costs`（node_id / message_id / character_id / kind / reason / score / source / excused / branch_id），story.db 15 → **16** 张；累计按「分支 + AI 扮演者」各算各的 |
| **闸门第二条件** | `directorGate` 多收 `cost: { total, limit }`：累计 ≥ 60 就锁（原因里带数字），与"强度 = 0"并列；**阈值只在后端**（`LIMIT`），前端不抄一份 |
| **账本 UI** | 输入台「📒 导演账本 32/60」：最近 30 条（天 / 类型 / 理由 / 分值），每行「赦免」（留痕不计分）与「撤销」（删掉）；关键词推断那条标「（推断）」。账本按钮**不跟着闸门锁** —— 锁住时恰恰要靠它解锁 |
| **不人工确认** | 这是**角色对这件事的真实看法**，不是可以拒绝的提案：不弹确认框、不进「演进提案」队列，与「后台静默演进」是两条线 |
| **剥标记** | 存库前就剥（气泡 / 历史 / 导出 / 记忆都不带），前端 `parse.ts::stripCostMarker` 再兜一次（只认最后一行）；`export.rs` 也兜一次（老库/手改数据）|

**验证**：Rust **380** 项（**360** 常规 + 20 ignored；新模块 `director` **17**，`generate_stream` 39 → **40**）· 前端 **157** 项（`directorGate` 11 → **17**，
新增 `tests/directorCost.test.cjs` **8**）· `tsc --noEmit` 0 错 · `npm run build` ✅。

**没做的 / 已知边界**：代价**不随时间衰减**（只靠人工「撤销 / 赦免」调）；关键词兜底故意保守（同类型要命中 ≥ 2 个词），
宁可漏记；换 AI 扮演者就是另一本账（换角色不加锁，这是"她对你的看法"而不是全局债务）。


**同日实测修正（dev「测试0」）**：用户用一条导演指令换到"有条件同意"，账本记 10 分 —— 但「待确认」里冒出
**强度 6 → 85 / 单向 → 双向 / 旧识 → 明恋**（置信度 0.92）。查下来是两条老毛病的合体：分析窗口拼最近 6 条，
把上一轮的「我爱你」和本轮 AI 正文里的「可我也撑不住再吵一次」缝成「表白 + 接受」；而「接受」词表里有**「我也」**这种两字词。
修法三件：① 分析只看**这一轮**（`last_round`）② `ACCEPTANCE` 删两字词 ③ **导演轮次只记事件、不提议数值**
（开挂不动关系强度，`event_logs` 记 `director_skip`）。详见 [E-AI-15](错误合集.md)。
**验证**：Rust **383** 项（**363** + 20 ignored；`evolution` 37 → **40**）。


**同日第二轮（协议撞车）**：同一条回复末尾同时出现 `〔导演代价〕条件：…` 和 `〔态度:接受〕` —— 两条协议都要求"最后一行"，
收据被挤上去 → **账没记**；记忆卡还把 `〔导演指令〕` 整块和收据都抄进了正文，并判成"表白已被接受"
（其实她只是被指令逼着让了一步）。修法：① 解析/剥离改成**末尾协议区**（各按标记抓，谁在前都行）；
② 记忆正文用 `strip_director_anywhere` 清指令块；③ 提示词要求两行都写，且态度行"照实写，被迫答应就写拒绝"。
详见 [E-AI-16](错误合集.md)。**验证**：Rust **388** 项（**368** + 20 ignored）· 前端 **160** 项。


**同日第三轮（协议进了历史）**：查 `debug_requests.tail_block` 确认 —— 这一轮**没有**注入【表态标记】
（用户那句「再来一次嘛」不含表白词），可 AI 自己写了 `〔态度:冷淡〕`。原因：态度标记存在 `messages` 里，
装配历史时只剥了导演指令 → 模型每轮都看见"惯例"，照着补；表外值解析不了 → 也不剥 → 露成气泡小方块。
同一轮收据还被写成 `〔导演代价〕类型：条件：理由：…`（抽象字段名被当字面量）→ 类型读不出、理由超 32 字 → 整笔账丢掉。
修法：① 历史与回顾都剥态度标记（`memory::strip_marker`）② 剥改成**按形状**（表外值也删）、解析仍严格
③ 注入段改成给一行**照抄的例子** + 禁止字段名 + "不要自创词"。详见 [E-AI-17](错误合集.md)。
**验证**：Rust **390** 项（**370** + 20 ignored）· 前端 **161** 项。


**同日第四轮（用户验收口径）**：① 老故事自动日摘要报 `no such column: day_summary_at` ——
`ensure_timeline_day_summary_at_column` 只在**建库**路径里被调过，`open_story_pool` 的迁移并集漏了它（E-DB-14）；
② 【关键记忆】那一行是「被拒绝；对方理由：」后面空着 —— 判断落在「过滤前」，而 `reasons_text` 会把内部标记滤空（E-AI-18）。
两处都补了回归测试（造老表走生产入口 / 只给内部信号 + 有原话）。
**验证**：Rust **392** 项（**372** + 20 ignored）。


**同日第五轮（导演代价落到关系上）**：用户定稿 —— 开挂不只是记账，还要**自动扣关系强度**：
白给 **−10**、心软 **−5**（交换/条件/时限/压力 0，因为她换到了东西），夹到 **0** 不许负数，
**不进提案、不需确认**；结账后弹「已自动把关系强度下降 N」，账本那一行标「关系 −N」（存 `director_costs.rel_delta`）；
撤销按钮**暂时置灰**（赦免流程要重做成"问过她"再放开）。用户另定：**评估模型整套先删、后面重规划**。
**验证**：Rust **396** 项（**376** + 20 ignored）· 前端 **161** 项。


**评估模型整套删除（2026-10-27，用户定）**：判断"多余，后面重新规划"，于是整块移除：
`evaluate.rs` / `plugins/builtin/evaluate/` / `evaluate_reply` + `list_reply_evaluations` 两个命令 /
开发者工具的"回复评估"注入管线 / `evaluate.auto` 配置键 / 前端 `evals` 状态与 `EvalPanel`。
`reply_evaluations` 表在打开故事库时 `DROP TABLE IF EXISTS`（和当初删 `portrait_versions` 同口径）。
**验证**：Rust **393** 项（**373** + 20 ignored）· 前端 **161** 项 · `tsc` 0 错。


**同日第六轮（赦免要问过她）**：账本的一键赦免改成三段式 —— 「请求赦免」→（弹窗 + 可补一句）→ 盒子挂在对应 AI 回复下面 → 她回
〔赦免:同意〕/〔赦免:不同意〕→ 同意后按钮变「确认赦免」→ 才把这一笔标成已赦免 + **关系回补一半**。
盒子**不进剧情历史**；同一条消息最多 3 次、同一个**故事日**最多 5 次；3 次都没同意 → 软件再扣 5 点关系。
撤销只对**已赦免**的账开放。新表 pardon_requests（story.db 15 → 16，总数 18 → 19）。
**顺带**：末尾协议区原来只认「态度 / 导演代价」两种标记，导致〔赦免:…〕被当正文 —— 改成认**任意**〔…〕短标记。
**同日修正**：盒子先挂在「产生这笔账的那条」AI 回复下面（可能不是最新一条），用户说看不到 —— 改成挂在**当天最后一条消息**后面；
进故事 / 切天 / 切分支时一起加载，发出请求后自动滚到那条消息（用户实测「看不到盒子」）。
**同日第二轮**：还看不到 —— 是列表查询自身报错（LEFT JOIN 后裸写 `branch_id` → ambiguous），命令抛错前端只拿到空数组；
改成 `p.branch_id`，失败时把错误**弹出来**而不是只写 console（E-UI-17 补充）。
**同日第三轮（文案）**：盒子第二行改成「当时「XX」对你使用的导演指令是「…」，注意这里是当时的情况，不是现在」；
补充行改成「XX 想要补充的是：…」；再加两行「AI 理由是 / AI 想对你说（可以不说）」；导演指令原文与两个名字存进 `pardon_requests`，
盒子挪到当天末尾后仍能显示原话。
**验证**：Rust **401** 项（**381** + 20 ignored）· 前端 161 项。

### 2026-10-28 token 估算换口径 + 按真实 usage 校准（**v3.9.0**）

**同日第七轮（token 估算换口径）**：「字数 × 1.5」对英文提示词完全失真（英文 2.5 倍字数 → 2.5 倍 token；中文又高估 ~50%）。
改成按字符类别加权：非 ASCII 1 token/字、ASCII 字母数字 0.25、空白 0.15、标点 0.5（`tokens::estimate`，前端 `estimateTokens` 同系数）。
效果：固定区两段合计 **846**（旧公式会把同一段英文算成 4593，中文原文是 1451）。
**同日第八轮（用量回填 + 校准入口）**：主生成请求加 `stream_options.include_usage`，把最后一块 SSE 的
`usage.prompt_tokens` / `completion_tokens` 回填进 `debug_requests`（新列，老库自动 ALTER）。
参数页「Token 预算」显示「实测 / 估算（偏差）」与最近 50 条的平均倍数（目标 1.00）—— 这是后续调 `tokens.rs` 系数的依据。

**同日第九轮（按 usage 校准系数）**：两轮真实记录（5791/4567、6315/4966）都是偏高 27%，
于是把 `tokens.rs` 四个系数整体 ×0.787：汉字 **0.79** / 英文字母 0.20 / 空白 0.12 / 标点 0.39（前端同步）。
校准后实测 5 轮落在 **1.05~1.06**：±5% 属于中英文比例不同带来的内容差异，不再追 1.00（防过拟合）；
参数页阈值放宽到 1.10 / 0.90，只有长期越界才再动系数。
**测试卫生（同轮）**：`gen_cancel` 四个用例加锁（共用进程级登记表，并行时 count 被改）；
`budget_tests::recap_drops_oldest_when_over_budget` 改成按实际估算算预算（写死 250 token 在系数变化后失效）；
`generator_cloud` 元数据测试改用自己的目录（不再和并行清理抢 temp/）、`story_db` 缓存计时阈值放宽到 `2x + 50ms`（毫秒级测量，1.5x 太紧）。

**验证（3.9.0 收尾，2026-10-28 实测）**：Rust **411** 项（**391** 常规 + 20 `#[ignore]`）· 前端 **162** 项 ·
`tsc --noEmit` 0 错 · `npm run doclinks` **36 份 / 227 条链接 0 断链** · `npm run tauri build` 通过（本次构建窗口内无 `cargo:rustc-cfg=dev`）。

**发布**：**v3.9.0 已发布（2026-10-28）** —— MSI **9,297,920 字节**（8.87 MB）/
便携 zip **7,914,324 字节**（7.55 MB），sha256 见 `dist-package/SHA256SUMS-3.9.0.txt`
（msi `7bd2a7d8…` / zip `85bec06e…`）；发布说明正文见 [releases/v3.9.0.md](../user/releases/v3.9.0.md)。
**GitHub Release**：[v3.9.0](https://github.com/gu-chen-xi/story-weaver/releases/tag/v3.9.0) —— 三个附件已上传，
`gh release view` 回读的 digest 与本地 sha256 逐字符一致（7bd2a7d8… / 85bec06e… / 201 字节清单）。

> **target 里那份 3.8.0 预览包（别误传）**：10-27 20:52 误跑的一次 `npm run tauri build` 在
> `src-tauri/target/release/bundle/msi/` 留下 **`Story-Weaver_3.8.0_x64_en-US.msi`（9,248,768 字节 / `EA913A7E…`）** ——
> 它含导演代价，但版本号仍是 3.8.0（**已发布**的 3.8.0 是 9,211,904 / `C7A5CE77…`）。
> 3.9.0 重打时文件名不同、**没有**覆盖它，所以它还在原地：别当 3.8.0 重传，也别当 3.9.0 用；正式产物看 `dist-package/`。
> 仓库本身没受影响（target 不进 git，`dist-package/` 已 gitignore）。

### 2026-10-29 三维数值 / 关系账本 / 日结 / 时段（**v3.10.0**）

**一句话**：让"发生了什么"自己落到数值上 —— 但只动**短尾**（体力 / 理智 / 存在感、关系强度），
每一次都进账本、都能单条撤销；作息从"每轮猜"改成"点下一天时结一次"。

**① 关系强度账本（relation_changes）**：塘主定「负向自动、正向人工、每次自动写入带 source/revoked」，
于是补一张只增不改的账 —— `bump_strength` 每次改动都记一行（来源 / 类型 / 原因 / 节点 / 消息），
撤销 = 反向写一行 + 原行 `revoked=1`（单条撤销，夹 0~100，撤销行本身不可再撤）。
导演账本面板底部新增「关系变化（最近 5 条）」+ 撤销按钮（撤销后顺手刷新关系图谱）。
新表：story.db 16 → 17，总表数 19 → 20，分支感知 12 → 13。
**验证**：Rust **416** 项（**396** + 20 ignored）· 前端 162 项。

**② 三维数值（阶段①后端）**：按设计稿 v2 落地 —— 插件开关 `plugin.stat-growth.enabled`（默认关）、
`STAT_KINDS` 类型表（**12 个事件类**：受伤/生病/力竭/被欺骗/撞见无法解释的事/崩溃/被安抚/想通/被无视/被当众羞辱/被看见/被认可；
另 2 个作息类见 ④。**数字只在代码里**）、`settle` 只认协议区第一条、
`stat_changes` 账本 + 撤销、单条封顶（体力 15 / 理智 10 / 存在感 5）、存在感当天净额夹 ±5、同日同类型只算一次、换天不自动恢复。
提示词只在插件开启时注入【状态变化】段；协议行不进历史 / 记忆 / 导出 / 回顾（全链路剥）。
新表：story.db 17 → 18，总表数 20 → 21，分支感知 13 → 14。**验证**：Rust **426** 项（**406** + 20 ignored）。

**③ 阶段②（同日 · 前端）**：插件页新增卡「🌱 三维数值自动变化」（默认关；面板把类型表、单条上限、去重与恢复规则摊开）；
生成后 `stat-change` 事件 → 输入台提示「🌱 夏婉琴：体力 −10 → 40（熬夜）」；
导演监视器属性条下面新增「数值变化（最近 5 条）」+ 单条撤销（撤销后重拉角色）。

**④ 作息改日结（塘主定）**：删掉「没睡好」（模糊、天天扣 → 慢性失血），作息改成三态且**只在日结里判**：
点「下一天」→ `close_day`（独立 prompt，和 10 条/手动日摘要分开）：有剧情才调模型，输出摘要 + `〔作息〕角色：睡好|熬夜`；
`睡好` = 体力 +15 / 理智 +4、`熬夜` = 体力 −10、不写 = 不变；没有剧情的那天不调模型、不扣。
对话协议里的 `STAT_KINDS` 只剩「事件类」；`stat-change` 提示带上「（第 N 天）」。**验证**：Rust **430** 项（**410** + 20 ignored）。

**⑤ 时段标记（早/午/晚）**：输入台下拉（默认「早」、换天复位），存 `messages.meta` 不写正文，
消息头只在**变档**时显示 chip；日结 prompt 会带「（时段：早 → 晚）」帮助判作息。
`create_message` 新增 `tod` 参数（只认早/午/晚，坏数据当没标）；`Message` 增加 `tod` 字段（读 meta）。
**验证**：Rust **431** 项（**411** + 20 ignored）· 前端 162。
（这一条先按"待做"登记过一轮，当晚就接了 —— 现在 `close_day` 已经吃时段，不再是欠账。）

**⑥ 赦免请求带上设定与关系**：用户实测（强度 0 + 刚被冒犯）她回「我不太会认这个」——太软。
请求正文新增一段【你的设定与当前关系】：一句话人设 / 性格标签 / 行为准则 / 当下状态 / 对她与用户的关系（强度+档位+态势），
强度 ≤20 或态势破裂时**明令**「不要写心软、不要给台阶、不要主动靠近」。取不到数据写「（未填）」，不编造。
**验证**：Rust **435** 项（**415** + 20 ignored）。

**⑦ 提案冷却改口径**：用户实测「挂一条待确认，从此再也不弹」—— 旧逻辑 pending **无限期阻塞**同一目标。
新规则：① 同一节点只提一条；② 跨天允许再提（pending 不阻塞新的一天）；③ **只有 applied 才进 3 天冷却**，rejected 不冷却。
`in_cooldown` 增加 `node_id` 参数；新增 3 条测试。**验证**：Rust **434** 项（**414** + 20 ignored）。

**顺带修**：日结后刷新角色数值（否则属性条停在前一天的数）；阶段摘要不再抢提示位。

**边界说明（新文档章节）**：[README §5.3 责任边界与合规](../../README.md#53-责任边界与合规) ——
事实进角色 / 解释进审批、短尾自动 / 长尾人工、**自动必须可撤销**；生死与不可逆损伤只能人工；手改数值永远优先。

**验证（3.10.0 收尾，2026-10-29 实测）**：Rust **435** 项（**415** 常规 + 20 `#[ignore]`）· 前端 **162** 项 ·
`tsc --noEmit` 0 错 · `npm run doclinks` **37 份 / 233 条链接 0 断链** · 本次构建窗口内无 `cargo:rustc-cfg=dev`。

**发布**：**v3.10.0 已发布（2026-10-29）** —— MSI **9,396,224 字节**（8.96 MB）/
便携 zip **8,013,701 字节**（7.64 MB），sha256 见 `dist-package/SHA256SUMS-3.10.0.txt`
（msi `fe6cfd6b…` / zip `1198cf60…`，清单 203 字节）；发布说明正文见 [releases/v3.10.0.md](../user/releases/v3.10.0.md)。
**GitHub Release**：[v3.10.0](https://github.com/gu-chen-xi/story-weaver/releases/tag/v3.10.0) —— 三个附件已上传，gh 回读的 digest 与本地 sha256 逐字符一致。
打包实测：解包 MSI 只有 `app.exe`（24,729,600）+ `app_lib.dll`（1,736,704），便携 exe 拷空目录能起窗口（标题「织梦机」，FileVersion 3.10.0）。

### 2026-10-30 章节 / 伏笔 / 承诺结算 / 代价衰减（**v3.11.0**）

**一句话**：从"一天一天地写"变成"一章一章地看" —— 已经写好的天能被圈成章，进度 / 字数 / 伏笔 / 承诺都挂到章上；
顺手把三处"看不见"修了（嵌套分支读不到父分支的承诺、章序跳号、提示跑进对话区）。

**① 章节（阶段①后端）**：`chapters` + `chapter_nodes` 两张表（章↔天多对多）+ 六条命令
（list / create / update / set_nodes / delete / unassigned_days）；字数按关联天的消息字符现算、**不冗余存储**；
删章不删剧情。6 条测试（含分支隔离、未归章天）。**验证**：Rust **441** 项（**421** + 20 ignored）· 前端 162。

**② 章节（阶段①前端）**：侧栏「📖 历史章节」→ `views/ChaptersPage.tsx`；章卡（章号/标题/关联天/字数/天数/状态）、
「＋ 新建章」多选圈天（**保持点击顺序**，已归章的天标「第 N 章」）、「打开」跳剧情区第一天、两步确认删除、
底部「还有 N 天没归章」；建章后**回读自检**（列表里找不到、或 node_ids 数量与所选不符 → 直接提示传参问题）。
纯逻辑抽到 `src/lib/chapters.ts`（多选保序 / 摘要 / 按钮可用条件 / 归属 / 字数），+5 条前端测试。
**验证**：前端 **167** 项 · Rust 441 项。

**③ 本章目标（阶段②）**：`outline.rs` —— `outline.inject`（缺省开，只有 `false/0/off` 才关）、`goal_block`（空/空白 → 不发）、
`chapter_for_node`（多对多取**章序最小**的章）；尾部块最后追加【本章目标】+ 两条约束（不提前收束 / 目标是方向不是台词），
**不含幕结构、情节点、数字**；章卡加「编辑」（标题/幕/章序/梗概/目标/目标字数/状态）+ 顶部「本章目标注入」开关。
4 条测试。**验证**：Rust **445** 项（**425** + 20 ignored）· 前端 167。

**④ 一天只属于一章（用户定）**：章↔天 语义改**独占** —— `set_nodes_in` 加入前先把这些天从别的章摘掉
（表结构仍是多值，语义独占）；新建章对话框不再列出已被占用的天，并写明「一天只属于一章」。
+1 条测试（A 章先占第 2 天，B 章再占 → A 自动失去）。**验证**：Rust **446** 项（**426** + 20 ignored）。

**⑤ 伏笔台账（阶段③）**：新表 `foreshadows`（branch_id / text / planted_chapter_id / planted_node_id /
window_chapters 默认 **3** / payoff_chapter_id / status / source / note）+ `foreshadow.rs`：
`list_in`（**逾期现算，不落库**）/ `create_in`（空文本拒绝）/ `update_in` / `delete_in`；
逾期纯函数 `is_overdue` 只认 `planted` 且「当前最大章序 − 埋下章序 > 窗口」（回收 / 废弃 / 提议都不算）。
前端在历史章节页底部加伏笔区（手标 + 列表 + 接受/拒绝提议 + 已回收 + 删除 + 逾期标红）。4 条测试。
**验证**：Rust **450** 项（**430** + 20 ignored）· 前端 167。

**⑥ 伏笔自动提议（规则扫描，方案 1）**：`candidate_sentences` 按句切分，只收 **6~80 字**且命中
「答应/约定/保证/发誓/说好/下次/等你/承诺」或「没说/没答/没提/没人/未说/不知道/为什么/留下…」的句子，
一条摘要**最多 3 句**；`scan_proposals_in` 只扫**已归章的天摘要**、一次**最多 5 条**、同文本（含 rejected→dropped）
不重复提，写 `proposed` + `source=ai`；前端伏笔区加「扫描候选」，0 条时明说"宁缺勿滥"。**零 API 成本**。
4 条新测试（只收强信号 / 太短太长拒绝 / 同段去重 / 扫描幂等且全为 proposed+ai）。
**验证**：Rust **454** 项（**434** + 20 ignored）· 前端 167。
> 到此为止，不再往下堆：语义扫描属于另一件事（见 §二）。

**⑦ 修：新建章的选天只列当前分支**（用户实测「第 2 天」出现 4 次、「第 3 天」5 次）：`ChaptersPage` 加 `branchId`，
`dayNodes` 先按 `node.branch_id === 当前分支` 过滤（`null` = 主线）；弹窗提示改成「只列主线/当前分支上的天」。
与「一天只属一章」叠加后，选择器里每个天只出现一次。**验证**：Rust **454** 项（**434** + 20 ignored）· 前端 167。

**⑧ 修：章序按分支各自编号**（用户实测 01、03 跳号）：`create_in` 原来取**全库** MAX(order_no) → 改按 `branch_id` 取 MAX+1；
新增 `normalize_orders` 把某分支重排成 1..n（建立后与删除后各跑一次，老数据跳号会被抹平、删章不留洞）；
顺带修一个隐蔽 bug：`SELECT branch_id` 为 NULL 时被解成空串 → 归一化筛错分支（改 `Option<Option<String>>`）。
2 条测试。**验证**：Rust **456** 项（**436** + 20 ignored）。

**⑨ 阶段④：按章导出全书**：`export_by_chapters` —— 读章（按章序）→ 复用 `load_story_export` 的正文（协议行已剥）；
md 用 `## 第 N 章 X`、txt 用纯文本行；**章内不再出现「第 N 天」**；未归章的天收在末尾「【未归章】」
（一条不丢；没有未归章时整段不出现）；无章时明确报错（提示先建章或改用按天导出）。
命令 `export_chapters(storyId, format?)`，历史章节页加「📚 导出全书」（无章禁用）。2 条测试。
**验证**：Rust **458** 项（**438** + 20 ignored）· 前端 167。

**⑩ 导出带 AI 声明 + 章节页提示改 T1**：① 按章导出的 md/txt 末尾复用按天导出已有的 `AI_NOTICE_MD/TXT`
（法规口径一致，测试断言必须含「【AI 生成内容声明】」）；② 章节页的建章/保存/删除/导出/伏笔提示原来走 **T3 剧情区 msg**
（用户实测：提示跑对话区去了），改成 `ToastProvider`（右下角 **T1**），toast 语气表补 `📚`。
**验证**：Rust **458** 项（**438** + 20 ignored）· 前端 167 · doclinks 39 份 / 237 条 0 断。

**⑪ 统计卡（原型图一）+ 排版 A/F**：四张卡 —— 完成进度（已定稿/总章数 + 百分比）、累计字数（**含目标字数进度**）、
未归章天数、伏笔（**含逾期数**）；顶部「卡片墙 / 状态看板」切换 —— A：章号水印 + 第 N 幕 + 梗概两行 +
字数/天数/状态/有目标 + 打开·编辑·删（两步确认）；F：草稿 / 修订中 / 已定稿三列，**点卡片推进状态**
（草稿→修订中→已定稿→草稿），不做拖拽。
原型里的「历史版本 / AI 生成占比」按用户决定**丢弃** —— 没有章版本表、消息也没有来源标记，AI 百分百生成没有比较意义
（章版本 → §2.1 #9 欠账；消息来源标记 → §2.2 **明确不做**）；C（版本历史 + diff）留待单独判断。**验证**：Rust **458** 项 · 前端 167。

**⑫ 导演代价按故事日衰减 + 删「AI 补全」**：
① `decayed_score(score, days) = max(0, score − 5 × ⌊days/10⌋)`，账本累计分按每条旧账「距今多少个故事日」衰减后求和；
`ledger_in` 增 `current_node_id`、命令 `list_director_costs` 增 `currentNodeId`（前端传当前天）；
**老数据不用迁移，纯计算** —— 原始记录 / 时间 / 理由都留着，撤销与赦免照旧。+1 条测试（0/9/10/25/30 天边界与地板 0）。
② 世界观设定删掉「✨ AI 补全（规划中）」按钮（用户决定不做，没有消费者）。
**验证**：Rust **459** 项（**439** + 20 ignored）· 前端 167。

**⑬ 关系图谱：双向关系画反向虚线**：双向关系在主线上沿**法向偏移 4px** 画一条虚线（`strokeDasharray 4 3`），
带独立的浅灰小箭头（新 `marker arrBack`，6×6）指回起点；单向关系不变；标注只画一次，避免与反向线叠字。
**验证**：Rust **459** 项 · 前端 167。

**⑭ 承诺：协议 → 判定 v2 → 允许多条 → 三态徽标 → 三条结算路**（同一天五刀，一条线走完）：
1. **协议第一刀**：新 `promise.rs` —— 兼容 `〔承诺〕兑现` 与 `〔承诺:未兑现〕`，未兑现 / 食言 → `Some(false)`；
   `strip_line` **只剥整行**（正文里的「我答应过」不动）；`is_protocol_line` 放宽到「〔承诺」前缀（历史/记忆装配同样认得）。
   **验证**：Rust **461** 项（**441** + 20 ignored）。
2. **判定 v2**：`promise_is_valid(text, matched)` —— 命中词**前 8 字**看否定与转述、**后 30 字**看威胁、**整句开头**看条件
   （如果/要是/假如/除非）；`extract_events` 的 promise 分支改用 `filter(...)`，误判不再生成记忆。
   +1 条测试（5 个用例：正常 / 否定 / 威胁 / 转述 / 条件）。**验证**：Rust **462** 项（**442** + 20 ignored）。
3. **允许多条（用户选 A）**：promise 成为第二个例外类型（不再「只记第一次」），每条 front matter 带 `promise_state: 待兑现`；
   `settle_promise_in` 只改**最近一条待兑现**（`已兑现` / `未兑现`），没有待兑现就返回 `None`（**不新建、不猜**）；
   既有"只记一次"的测试改用「牺牲」验证。**验证**：Rust **463** 项（**443** + 20 ignored）。
4. **三态徽标**：`Memory` 增 `promise_state`；新命令 `memory_promise_state(storyId, id, state)` 只接受三态、直接改磁盘
   front matter（人工补兑现）；`KeyMemories` 承诺卡显示彩色徽标（待兑现黄 / 已兑现绿 / 未兑现红），点一下循环切。
   **验证**：Rust **463** 项 · 前端 167。
   > 到这一步，前面几刀留下的两条「**仍待做**」（承诺允许多条 / 记忆卡三态徽标）**已全部完成**；
   > 承诺这条线只剩"结算判定不看祖先链"这个已知边界（记在 §二 与 [E-AI-23](错误合集.md)）。
5. **三条结算路**：① 模型（有「待兑现」才注入一行兑现协议 `promise::hint`，**没有就零 token**）；
   ② 作者手打（用户消息里的 `〔承诺〕兑现` 解析成 **manual** 并剥掉，不进提示词/历史）；
   ③ 人点徽标（记忆卡）。front matter 记 `promise_source: model | manual` 记来源；
   `has_pending_promise` **只读 memories 目录、本地扫描、不发请求**。**验证**：Rust **443** 项常规 · 前端 167。

**⑮ 修：关键记忆改「祖先链」可见**（用户实测 · 故事 4：第 4 层分支 6→8→12 看不到 6 分支第 7 天的承诺）：
旧逻辑按 `branch_id` **相等**过滤。新 `branch_visible(mem_branch, ancestors)` —— 主线=共享段恒可见、
分支需在**祖先链**上、**兄弟分支互不可见**；`ancestors_of` 沿 `branches.source_branch_id` 上溯（带 **64 层**防环）；
注入处改用 `list_for_ancestors_in` 取代 `list_for_branch`。**不去重**（用户定：同日同类型多出来的一条保留，自己删）。
+1 条测试（三层嵌套看见祖先、兄弟隔离、别人的祖先链不算）。
**验证**：Rust **464** 项（**444** + 20 ignored）· 前端 **167** 项 · `tsc --noEmit` 0 错 · build ✅。

**⑯ 发版前写文档时抓到的两个洞（同一晚修掉）**：
① **手标伏笔一入库就判逾期** —— 界面只传文本 + 窗口，`planted_chapter_id` 是 NULL、章序记 0，
而逾期公式是 `最大章序 − 0 > 窗口(3)`，于是**故事超过 3 章时，刚写的一条立刻标红**。
改：`is_overdue` 加 `planted_order > 0`（**不知道埋在哪一章 ≠ 逾期**），补 1 条断言；
代价是手标伏笔**不会自动逾期**（要按章判，得先在界面加「埋在哪章」→ 见 §二 #9）。
② **`〔承诺:未兑现〕` 带冒号的写法剥不掉** —— `parse_line` 按前缀认、`strip_line` 只认带 `〕` 的 `TAG`，
结算生效了但那行字留在正文 / 历史 / 导出里。
改：两者统一用 `PREFIX = "〔承诺"`，+1 条测试（带冒号写法也剥、剥完不含"承诺"三字）。
③ **两处过期文案**（顺手，不是功能）：插件页 stat-growth 面板写着已删除的「没睡好 −5」、记忆卡写「承诺每种只记第一次」——
改成真实类型表与"承诺允许多条"。
**验证**：Rust **465** 项（**445** + 20 ignored）· 前端 167 · `tsc` 0 错。**两个洞都是 3.11.0 打包前修的，
产物是修后重打的**。

**验证（3.11.0 收尾，2026-10-30 实测）**：Rust **465** 项（**445** 常规 + 20 `#[ignore]`）· 前端 **167** 项 ·
`tsc --noEmit` 0 错（同晚安全修复合并后为 **472** 项 / **452** 常规，见下一节） · `npm run doclinks` **41 份 / 247 条链接 0 断链** · 本次构建窗口内无 `cargo:rustc-cfg=dev`。

**发布**：**v3.11.0 已发布（2026-10-30）** —— GitHub Release: https://github.com/gu-chen-xi/story-weaver/releases/tag/v3.11.0 —— MSI **9,555,968 字节**（9.11 MB）/
便携 zip **8,177,237 字节**（7.80 MB），sha256 见 `dist-package/SHA256SUMS-3.11.0.txt`
（msi `807ffca0…` / zip `b1f4a58f…`，清单 201 字节、无 BOM）；发布说明正文见 [releases/v3.11.0.md](../user/releases/v3.11.0.md)。
打包实测（洞修完后**重打**的那一套）：解包 MSI 只有 `app.exe`（25,395,200）+ `app_lib.dll`（1,736,704），便携 exe 拷空目录能起窗口
（标题「织梦机」，FileVersion 3.11.0）。

**待做（这一版明确留下的，都已进 §二）**：伏笔语义扫描 · 章↔天拖拽调整 ·
Ollama 本地模型接入；「消息来源标记 / AI 生成占比」2026-10-30 定为 **明确不做**（成本高于收益，§2.2）。

### 2026-10-30 · 安全审计与两批修复（同晚，3.11.0 发布前）

**一句话**：做了一轮静态 + 动态的安全审计（攻击者模型：排除"管理员已被拿下"，即恶意模型服务端 / 恶意导入文件 /
同机低权限进程 / 本地绘图服务被冒充 / 网络中间人），红线 1/2/3/4(connect-src)/5/6/7 逐条回归通过；
**没有找到"远程直接打穿"的洞**，但抓到 3 个该修的（F-01/F-02/F-03）+ 1 个健壮性问题（F-07），两天内两批修完。
完整报告：[安全审计-2026-10-30.md](../archive/安全审计-2026-10-30.md)（含动态复现代码路径与证据）。

**① F-01 云端返回的图片 URL 被当成可信（中 · 已动态实测）**：`download()` 直接 GET 服务端给的 `url`，
还把 `Authorization: Bearer <key>` 一起带上。恶意绘图服务可让它返回 `127.0.0.1` / `192.168.*` / `169.254.169.254`，
**由本机发起**请求（SSRF、打内网、读云元数据）；中间人也能把 url 指到自己主机上白拿 Key。
修：新纯函数 `classify_download_url()` —— 同源（`base_url` / 自定义请求地址）放行且带鉴权；
跨源只准 `https` + 公网且**不带任何凭证**；非 http(s)、降级、本机/内网/链路本地一律拒（同源除外，本地 SD 不受影响）。

**② F-02 下载大小限制在"读完"之后（中低 · 已动态实测）**：`resp.bytes()` 全量入内存后才查 32MB —— 限制只是事后拒绝。
修：先看 `Content-Length`（超限**不开始下载**），无长度时 `chunk()` 流式累计、超限即中止。

**③ F-03 审批队列落地不核对 `before`（低）**：`apply_group_inner` 读出当前值 → 把 `new_value` 直接拼进去 → UPDATE，
**没有**比对提案里存的 `old_value`。后果：提案排队期间数据被改过，确认会覆盖中间改动，审计里记的 `before` 还失真
（和 `check::apply_check_patch` 的 `values_equal` 口径不一致）。修：`ensure_group_fresh()` 逐条核对，对不上**整组拒绝**
并提示「提案已过期」；批量落地改成"**先对基线逐组核对 → 再打快照 → 再落地"**（第一版做反了，被
`batch_confirm_applies_all_but_takes_one_snapshot` 当场逮住）。

**④ F-07 建窗口失败是裸 panic（低 · 动态发现）**：Tauri 在 setup 钩子**之前**按配置建窗，失败直接
`panic!("Failed to setup app")` —— 那时 dialog 插件还没注册，用户看到的就是"一闪即没"，没有任何提示。
修：`tauri.conf.json` 主窗口 `"create": false`，`lib.rs` 在 setup 里（dialog 注册之后、**DB 初始化之前**）自己建，
失败走 `fatal_startup`：写 `startup-error.log` + 弹「织梦机 · 启动失败」+ `exit(1)`。放在建库之前是**有意的** ——
第二个实例要在这里就退出，不能先把临时快照动一遍再死。

**⑤ 没修的（都留成欠账，见 §2.1）**：F-04 CSP `script-src` 仍带 `'unsafe-inline'`（纵深；当前注入点全 0，属"将来引
markdown→HTML 就该补"）；F-05 155 个自注册命令对 main 窗口全量开放（信息级 —— **但做外部插件前必须先有命令白名单/能力域**，
`types.ts` 的 `lazy()` 口子一开，它就从"信息"升到"高"）—— **口径修正（2026-11-01）**：那个 155 是数 `#[tauri::command]` 标注得到的，
`invoke_handler` 里真正注册的是 130 个（3.12 是 133），见 [错误合集 E-DOC-06](错误合集.md)；F-06 `assetProtocol **` 复核结论与 SECURITY §3.2 一致（不动）。
另有 F-01 的取舍：跨域图床要鉴权会 401，正确解法是加 `portrait.cloud_download_hosts` 白名单键，本期没做。

**验证**：`cargo test --lib` **472** 项（**452** + 20 `#[ignore]`）—— 这批新增 **7** 条
（`generator_cloud` 5 条下载准入/限长、`evolution` 2 条过期提案/正常路径）；前端 167 · `tsc` 0 错 · build ✅。

**行为变化（用户能感知的三条）**：① 云端图片地址与配置不同源时只接受 https+公网且不带鉴权（同源含本地 SD 不受影响）；
② 确认提案时若中途被改过 → 提示「提案已过期」而不是覆盖；③ 启动失败（第二实例 / WebView2 配置目录被占）→
弹对话框 + 写日志，不再静默消失。

> ✅ **产物状态**：3.11.0 的 MSI / zip 已在 **23:13 按这批修复之后重打**（MSI 9,555,968 / zip 8,177,237，
> sha256 见发布说明与 `dist-package/SHA256SUMS-3.11.0.txt`，清单 201 字节无 BOM），源码与产物一致。

### 2026-10-31 ~ 11-01 本地模型 / 章节拖拽 / 请求快照（**v3.12.0**）

**一句话**：把"模型"这件事交还给用户（Ollama 本地跑主模型、本地扫伏笔），把"界面"上欠的两笔账还掉
（章↔天能拖、请求快照能看原文），顺手修了三处会把人骗过去的坏数据（假分叉、两张主线卡、未归章一片空白）。

**① 接线事故 + 三条清理**：`StoryInput` 的 `list_director_costs` 实参被注释吃掉（`characterName` 跑到 `//` 后面）→
后端必填参数缺失 → Tauri reject → 前端 catch 清空账本 → **面板永远"没记过账"、闸门永远不锁**，而 167 条纯函数测试全绿；
修 + 补**源码扫描守卫**两条（实参含 `characterName`/`currentNodeId`、`applyPardon` 后重拉关系）；
② 删掉无消费者且带后门的 `excuse_director_cost`（连同 `director::excuse`）；③ 赦免回补关系后补 `loadRelations`；
④ 关键词兜底只记账、**不再扣关系强度**（只认 `source=model` 的收据）。
**验证**：Rust **473** 项（**453** + 20）· 前端 **169**。

**② 清掉 3 个无消费者命令**：`set_phase_min_days`（阈值其实由 `run_phase_summary` 的 saveAsDefault 写入）、
`save_phase_summary`、`list_phase_summaries`（前端用 `list_phase_rows`）；后端保留内部用的 `_in` 版本。
**`set_chapter_nodes` 不删** —— 它是"改某章关联的天"的接口，这一版做章编辑时要用。
**验证**：Rust **473** 项（**453** + 20）。

**③ 开发者模式整页重写为「请求快照」**：删掉原 `DevToolsPage` 的注入/体检/造样例/回顾试算，只留**只读查看"当时发给模型的原文"**
（系统提示词 / 历史 / 本轮输入 / 尾部协议 / AI 回复，可复制）；数据源是已有的 `debug_requests`（**不新增采集**）。
后端新增 `snapshots.rs`（`list_in` / `get_in`，2 条测试）。**验证**：Rust **475** 项（**455** + 20）· 前端 169。

**④ 请求快照只给开发构建**（用户定：用户版不关心当时传了什么）：前端恢复 `import.meta.env.DEV` 门禁，
后端两条命令加 `dev_snapshot_guard()`（`cfg!(debug_assertions)` 为假直接报错），双保险。

**⑤ 快照页渲染**：①「历史」不再是一行挤着的 JSON —— 解析成每条一块（角色 chip + 真换行 + 字符数）；
② 所有页签里的 `【…】` 段用主题橙加粗高亮，分段/协议一眼可见。转义只在**渲染**时还原，存储与请求不变。

**⑥ 快照页：按天筛选 + 关键记忆 / 回顾检索两个标签**：列表可按节点过滤（只看第 N 天）；
新增「关键记忆」（从 `tail_block` 切 `【关键记忆】`）与「回顾检索」（从 `system_prompt` 切 `【相关旧日记忆】`），
没注入时明确写原因。顺带确认：关键记忆本来就**在 `tail_block` 里**（之前没看到是因为它在"尾部协议"中段）。

**⑦ 快照下拉复用「药丸条」的天数列**：不再从 `debug_requests` 反推节点（那张表会留下已删节点的 id）——
用同一套 `buildDayTree` + `branchPathIds` → `flattenDays`，药丸条对这里就对。

**⑧ 生成参数页去掉重复的 Prompt 工具**：删掉「📋 复制整段 / ⬇ 导出 .txt / 对比 diff」三件套（与「Prompt 预览」里的
复制完整 prompt 重复，行级 diff 又与快照页重叠），连带删掉 `fullPrompt/diffLines/selS/btnS`；
抬头那行重复的「上下文窗口 × 系数 − 输出预留」也删了。

**⑨ 再收一行**：把「记录节点 … 实际带 N 条消息」与「📐 估算校准 …」合并成同一行（`｜` 分隔）——
先看"这次带了什么"，再看"估算准不准"。用户明确说开发者工具那四个可选方向都先不做。

**⑩ 承诺判定再加一类排除**：回忆/追问句（「你还记得我答应你的事嘛」「你答应过什么」）**不是在承诺** ——
命中词前 8 字含 `记得 / 忘了 / 忘没忘 / 说过 / 提过` 就不记；+2 条用例（含正常承诺仍保留）。
**判定从四道排除变五道**。

**⑪ 主线「插入事件」parent 为空**（用户实测：第 12 天在树里飘到第 13 天后面、药丸条里消失）：
`create_node_at_day_with` 的父查询写死 `?2`，而主线（`branch=None`）的 `branch_clause` 是 `branch_id IS NULL`、**不占位**
→ 绑定错位 → `sort_order < NULL` → parent 为空。修占位符编号 + 打开故事时 `repair_orphan_day_parents` 自动挂回前一天（幂等）；
快照页节点下拉也过滤掉「已删除节点」。
**验证**：Rust **477** 项（**457** + 20）· 前端 169。

**⑫ 树状图孤儿兜底**：`buildDayTree` 遇到 parent 为空/指向已删节点时，按 `sort_order` 挂回**同分支前一个节点**，
只有真·第一天才是根 —— 坏数据也不会出现"两张主线卡"；后端 repair 仍是正解，这里只是渲染兜底。+1 条前端测试。

**⑬ 假分叉兜底**：用户实测（打包版数据根 `%APPDATA%\com.guchenxi.story-weaver`，故事「321」6 个节点）——
第 5 天与第 6 天**同时挂在第 4 天**，而 `branches` 表为空 → 树状图如实画成分叉。这不是渲染 bug，是库里存在假分叉。
新增 `repair_linear_mainline`：**没有任何分支时**按 `sort_order` 把主线捋成一条链（幂等；有分支的故事不动）。
**验证**：Rust **479** 项（**459** + 20）· 前端 170。

**⑭ 假分叉真因：中间插入不改后一个节点的 parent**：用户复现「建 1~6 → 删第 5 天 → 插入第 5 天」，第 6 天仍挂第 4 天
→ 第 4 天两个孩子。修：插入后把**同一父节点下紧邻的下一个节点**改挂到新节点；+1 条回归测试（6 个节点、0 个分叉）。
`repair_linear_mainline` 负责把已有坏数据捋直（打开故事时）。
**验证**：Rust **480** 项（**460** + 20）· 前端 170。

**⑮ 章编辑接入 `set_chapter_nodes`**：编辑面板加「关联的天（N）」多选（只列本分支、未被别的章占用的天），
保存时 `update_chapter` + `set_chapter_nodes` 一起提交；建错章不用删章重建。**这一步把 3.11 留的"注册了没入口"补上了**。

**⑯ 章 ↔ 天 拖拽**：章卡上的天 chip 可拖到另一章（改归属）；底部「未归章」既能把天拖进章、也能把章里的天拖回来（移出）。
落点高亮、失败 toast；用的是同一个 `set_chapter_nodes`。

**⑰ 拖拽修两轮**（用户实测"禁止光标 + 松手没反应"）：① 天 chip 原来没插进卡片（插到了别处）→ 现在**卡片里**列天，可拖；
② 卡片 `dragover` 加 `stopPropagation` + `dropEffect=move`，drop 打日志便于排查；③「未归章」区常驻（free 为空时也显示），
不然"把章里的天拖出来"没有落点；④ 落点只认卡片墙的章卡 + 未归章区（看板卡暂不是落点）。

**⑱ 拖拽的真凶：Tauri 的 `dragDropEnabled`**：Windows 上它默认 `true` → 由宿主拦走 drag/drop 事件，网页里的
`dragover/drop` 根本收不到。在 `tauri.conf.json` 的窗口加 `"dragDropEnabled": false` 才走 HTML5 拖拽。
代价：**窗口不再接收系统文件拖入**（本项目没有该功能，导入都走对话框）。用户实测 dev 与 sync:run 都拖不动，正是这条没改。

**⑲ 未归章的天不该要求"有正文"**：用户实测（新故事 1~12 天、只写了前 6 天）—— 7~12 天没有消息，
`unassigned_days` 里的 `EXISTS(messages)` 把它们排除了，底部显示「全部已归章」，拖都拖不进去。去掉该过滤：只要节点存在、
未归章就列出来（字数 0 也正常），测试同步改。

**⑳ Ollama 本地模型插件**（顺序 3/5 第一阶段）：插件页真实卡片（不再是占位）—— 地址（默认 `127.0.0.1:11434`）+
「检查连接」（读 `/api/version`）+ 模型名 + 上下文四档 + 伏笔扫描开关；`ollama_get/set/probe` 三条命令；
**主模型单路**：开启时 `chat_override` 直接替换 `base_url`/`model`/`ctx`（不走 keychain、去掉 `stream_options`），
连不上或没填模型名**直接报错不回落**；不下载、不启动 Ollama。适配目标 **Ollama 0.6+（Windows）**，实际版本由「检查连接」读出来显示。
**验证**：Rust **481** 项（**461** + 20）· 前端 170。

**㉑ Ollama 实测**：本机 `/api/version` = **0.40.11**；dev 数据根「测试1」最近三次请求 `model=qwen2.5:7b`、`status=ok`，
确认走的是本地（prompt/completion tokens 为 0 —— 本地模式去掉了 `stream_options`，拿不到 usage）。适配目标版本改为 **0.40.11**。

**㉒ 「测试对话」+ 本地无 usage 的说明**：插件卡加「测试对话」—— 只用插件里的地址/模型发一句「请只回复两个字：你好」，
与云端完全隔离（不读 `model.*`、不读 keychain），返回内容或报错直接显示；命令 `ollama_test_chat`。
SPEC §5.2 写明：本地请求没有 `prompt_tokens`，参数页不显示「实测/估算」、全局校准也不统计本地请求 —— **不是 bug**。
模型名不做下拉；不做失败回退。**验证**：Rust **482** 项（**462** + 20）。

**㉓ 上下文档位加 32k**：与「生成参数」页的 32k 基准对齐（32k/64k/128k/256k/1M，非法值落回 32k）。
**这个值只用于软件内部预算**（`input_budget_of`），**不下发给 Ollama** —— 本地真实上下文由 Ollama 自己的
`num_ctx` / `OLLAMA_CONTEXT_LENGTH` 决定；面板上写了这句提示，免得当成"改了就生效"。

**㉔ 本地扫描伏笔**：`scan_foreshadow_local` —— 每批 **2 章**，输入 = **全部日摘要** + 本批两章原文（单批压到 ~2 万字符），
严格行协议 `〔伏笔〕第 N 章：…`，找不到回「无」（提示词禁止硬找）；每章不限、**单次 20 条封顶**；`source=local` 进同一个「提议」列表；
轮次进度发 `foreshadow-local` 事件；章数为 0 直接返回不调模型。界面：「历史章节」伏笔区多一个「🧠 本地扫描伏笔」。
SPEC 新增 §4.18。**验证**：Rust **482** 项（**462** + 20）· 前端 170 · tsc 0 · build ✅。

**㉕ 跨批接续，再改成累积**：第二轮起把已发现的候选带进上下文（明说"不要重复，只用来接续判断"）；
后来从"只带上一批"改成**累积最近 10 条** —— 避免某一轮没找到就把早先候选丢掉；超过 10 条丢最旧的。
解决"第 1 章埋、第 3 章收"跨批看不见的问题；不额外增加调用次数。

**㉖ 显示条件减重**：按钮只看「扫描伏笔走本地」是否勾选（后端也只校验这一项），允许「本地扫伏笔 + 云端写正文」——
辅助项与主模型解耦。

**㉗ 进度条 + 排查留痕 + 解析放宽**：① 进度条挂在伏笔区（每轮 +1，总数 = ⌈章数/2⌉）；② **每次扫描调用都写进
`debug_requests`**（`node_id=NULL`）——「请求快照」能看到当时的 system/user/原话，排查"规则扫到 3 条、本地一条没有"不用猜；
失败也记一行（`status=error`）；③ `parse_local_lines` 放宽：先剥列表符/编号，`〔伏笔〕 【伏笔】 [伏笔] ［伏笔］` 都认。
**验证**：Rust **483** 项（**463** + 20）· 前端 170。

**㉘ 轮数取整 + 伏笔示例**：① 轮数改成后端整数算 `(章数+1)/2`，事件新增 `rounds_total`（3 章 = 2 轮，不出 1.5）；
② 提示词加 5 类**示例**（物件 / 没说完的话 / 约定 / 反常细节 / 没交代的人或地方），并写明"只是例子、不限于这些写法"。
**用户实测**：日摘要里"埋了一句没说完的话"这种最明显的，7B 也没找出来，因为它不知道"什么算伏笔"。+1 条测试。
**验证**：Rust **484** 项（**464** + 20）· 前端 170。

**㉙ 实测对比**：用「测试1」的章数据直接打 Ollama —— 加示例前回复是「无。」，加示例后出现了 `〔伏笔〕第 1 章：…`。
结论：**7B 不是不会找，是不知道"什么算伏笔"**。另发现它会"找到一条 + 又说无"，所以输出约束改成**二选一形态**
（若干〔伏笔〕行，或「无」+ 一句原因，不许混写）。

**㉚ 第三轮修**：① 模型"太保守"→ 提示词加**硬规则**（材料里出现「没说完/没细说/没解释/约定/答应/改口」就必须至少列一条）；
② 模型把「第 11 天」写成「第 11 章」→ 提示词禁止 + 代码**只接受本批章号**，对不上落到本批第一章；
③ 模型会照抄格式行（`〔伏笔〕第 1 章：30 字以内的一句话`）→ 解析丢弃模板回声；④ 偶尔空回复 → 自动重试一次。
**验证**：Rust **485** 项（**465** + 20）· 前端 170。

**㉛ 第四轮修（噪声）**：用户实测"每跑一次候选都不一样，且进了一堆 `*心声*`"。① 提示词要求**用自己的话概括**、
不抄台词/心声、同一件事只列一次；② 解析丢弃含 `*` 的行与「【样例】」测试数据；③ 去重从"整串相等"改成
**去标点后的核**比较（`把话咽了回去。` = `…夜里，把话咽了回去。`），跨轮不再堆同义条目。
**验证**：Rust **487** 项（**467** + 20）· 前端 170。

**㉜ 第五轮修（台词噪声）**：模型把心声去掉 `*` 后照抄成句子（`他说这话之前，连我姓什么都没问过。`）。
改法：提示词要求**只写"东西/话题"**（不写谁做了什么、不出现我/你、不带句号、20 字内、不能光秃秃一个词）+ 解析层拦
「我/你」「？」「…」「「」；实测输出变成「没说完的那句话」「没交代的约定」「改口的承诺」这类；空回复额外记 `status=empty`。
**验证**：Rust **487** 项（**467** + 20）· 前端 170。

**㉝ 找到"第 2 批回空"的真因：Ollama 默认上下文 2048**。用户第 2 批原文约 2 万字符，
OpenAI 兼容端点（`/v1/chat/completions`）**不收 `num_ctx`** → 模型只看得到前 2048 token → 输出空/无关内容；
同长度输入改用原生 `/api/chat` + `options.num_ctx=32768` 就正常返回（实测 21.5s）。所以 `chat_once` 全部改走原生接口；
面板上加提示：主模型走 `/v1`，建议先设 `OLLAMA_CONTEXT_LENGTH=32768`。另：提示词补「心声/台词」定义，
user 里显式列出本批章号（模型仍会写超范围章号，入库时 clamp 到本批）。

**验证**：`cargo test --lib` **487** 项（**467** + 20 `#[ignore]`）· 前端 **170** 项（21 个文件）· `npx tsc --noEmit` 0 错 · `vite build` ✅ ·
`npm run doclinks` 42 份 md / 0 断链。

**发布**：`package.json` / `Cargo.toml` / `tauri.conf.json` 三处 3.12.0；MSI **9,670,656** 字节
（sha256 `8d72d9054c2160808770215dea52f04e06a12e117704e4b74e74e77d9752e323`）、
便携 zip **8,295,048** 字节（sha256 `eaf3cca6c56be8200e5ebbff4b2bf2cb5e68f78a93ddd0b969c73e14d66d5a83`）、
`SHA256SUMS-3.12.0.txt` **201** 字节（无 BOM、CRLF）；便携版内 `Story-Weaver.exe` **25,767,424** 字节 + `README.txt` 3146 字节。
zip 用 `node scripts/pack-portable.mjs` 打（3.11 起不再手搓，mtime 钉死、条目只允许两个）。

**待做（这一版明确留下的，都已进 §二）**：云端大模型语义扫描 ·
命令数口径（3.12 在这里写的"25 个未注册"是**数错了**，3.13 核实只剩 1 个，见 [E-DOC-08](错误合集.md)）·
本地扫描的跨批去重仍靠"累积 10 条"这种土办法（模型换说法就还会重复）。**不做的**（§2.2）：自动下载/启动 Ollama、模型列表发现。

### 2026-11-01 ~ 11-02 本地主对话 / 敏感词 / 回顾口径 / 数值台词（**v3.13.0**）

> 27 个提交。这一版没有新页面，全是"把已有的东西修到能用"：
> 本地模型终于**真按你选的上下文档位跑**、敏感词不再误伤也不漏字、
> 回顾说第 4 天就只给第 4 天、阶段摘要不再堆重复、数值第一次**真的压住台词长度**。

**① 本地主对话改走 Ollama 原生 `/api/chat`**（`generate_stream.rs`）。云端那条一个字没动（SSE + `/chat/completions` +
`stream_options`），只给本地分叉：URL 换 `{base}/api/chat`、body 用 `options.num_ctx`（= 面板档位）/ `options.num_predict`
（= `max_tokens`）、请求**不再带 Authorization**。新增 `StreamProtocol`（`Sse` / `Ndjson`）——
**请求格式和行格式是同一个选择的两半**，用枚举带着走，避免"URL 换本地了、行还按 SSE 读"这种半改。
本地 `done:true` 块里的 `prompt_eval_count` / `eval_count` 照旧回填 `debug_requests`，**本地第一次有真实用量**。
为什么必须走原生：兼容端点 `/v1/chat/completions` 不收 `num_ctx`（喂了也被忽略，实际按 2048 跑），
界面上 32k…1M 的档位等于摆设。**验证**：`stream_protocol_tests` 7 项（两套协议的行解析、用量只在结束块、协议串了不互相误读、脏行不中断）。

**② 敏感词过滤加强**（新模块 `src/lib/sensitive.ts`，225 行）。词表 **20 → 70 条**（仍按"辱骂/脏话"收口，不加题材词）；
匹配前先归一化（NFKC + 小写 + 剥零宽/空白/分隔符）→ `傻b` / `傻 逼` / `ＣＮＭ` 都拦得住；按首字建桶（1.6 万字的消息约 1.1ms）。
易误伤的短词加**前后护栏**，修掉 4 处实测误伤：`妈妈的`（"妈的"）、`狗日子`（"狗日"）、`体操你们`（"操你"）、`牛杂碎汤`/`杂种优势`。
输出侧：流式加 **8 字留字缓冲**（原来逐 chunk 替换，`傻`+`逼` 分两片就漏），渲染层再兜一遍
（`chat-done` 会从库里重读原文，原来流式期间的 `***` 会被盖回去 → 表现为"生成完又变回脏字"）。
输入侧保持硬拦并回显命中词；**改历史消息也拦**（先发正常话再编辑成脏话，原来能绕过去；只查"我"的消息，AI 那侧交给显示层）。
**导出保持不过滤**（用户定：数据要真实）。**验证**：`tests/sensitive.test.cjs` 14 项（此前这块 0 用例）。

**③ 回顾（RAG）改口径**（`recall.rs` / `recall/score.rs`）。原来 `day_exact` 只是个加分项，于是「我之前想说的是第 4 天的事情」
会把第 1、2、3 天一起带进来（分数都过阈值，`top_k=3` 全塞满）。现在：
**点名某一天 = 只要那一天**；**范围说法自动路径不接管**（「第 3 到第 5 天」交给手动按钮多选，判据是"连接词两侧 4 字内各有数字"）；
**未来天、当天、day-1、day-2 一律不给**，而且**手动也挡**（那几天本来就在近三天原文里），
列表里 `eligible=false` 直接置灰；手动改成**可多选**（连点几天 = 范围，`recallDays: Vec<i64>` 贯通前后端）。
新增命令 `recall_intent`：「回顾试算」现在**明说这一轮会不会真的注入**（原来只排序不说话，容易被误判成"这轮会带进去"）。
**验证**：`recall` 29 → 33 项（含 `diag_pinned_day_only` / `diag_recall_matrix` 两条真机诊断）。

**④ 阶段摘要不再重压**（`timeline/summary.rs` / `views/PhaseManager.tsx`）。根因：自动压缩原来 `ignore_covered = true`，
每次都从**最老的那几天**重来，于是「第 1~10 天」被一遍遍重压、堆成一堆重复行。现在**尊重已有覆盖**，
只压"还没被任何阶段摘要盖住"的天，攒够 x 天才压一段；另加 `phase_plan_stats`（已压缩 / 未压缩 / 还能压几段 / 下一段是哪几天，
纯读不调模型），摘要管理拆成**两个格子**；删一段、清重叠之后**立即刷新统计**（原来删完还留着旧值）。

**⑤ 关键记忆与关系**（`memory.rs` / `evolution.rs`），五处修正：
- **被拒的表白可以改判**：只要【关键记忆】里有"被拒绝的表白"，非表白轮就在块尾多给一条**反向出口**（"她这一轮真改主意了才写 `〔态度:接受〕`"）。
  同一轮**只教一处**（表白轮末尾的 `stance_hint` 已经在教，重叠会让模型写两行一样的标记）。改判时记 `accepted_day`，并**补一条关系跃迁提案**。
- **跃迁也认标记**：判定"这一轮接受了" = 词表命中 **或** 模型写了 `〔态度:接受〕`。实测第 13 天：表白词在用户那句里、回复只有「……好。」+ 标记，
  词表零命中 → 记忆卡改判了、提案却整条丢失。
- **关系归属三层**：角色锚点（我扮演 / AI 扮演，生成时落库 `play.my_role` / `play.ai_role`）＞ 双方名字 ＞ 单关系。
  实测第 14 天：「夏婉琴，…我喜欢你」「愿意」—— 谁都没提自己的名字，原来的名字门槛把提案挡掉了。
- **同一轮重复分析不累加**：`last_round` 指纹（FNV-1a 64）相同就不再 `attempts + 1`（用户实测一张卡从 4 次涨到 10 次）。
- **表白只认用户那句 / 她的告白单独一张卡**：AI 反过来告白不再记成"用户第 1 次表白"；新增 `ai_confession` 卡，
  由日摘要/日结顺手判（`〔告白〕角色名：原话` 协议行，剥掉不进摘要，每分支一条）。提示词里写清 `[用户]` / `[AI]` / 行内 `[角色名]` 的说话人判据。

**⑥ 数值**（`stat_change.rs` / `characters.rs`）。
- **数值影响台词**：三维五档 → **台词硬上限**（理智定底子：0-19 = 每句 ≤15 字 / 本段 ≤3 句 … 80-100 = ≤60 字 / ≤12 句；
  体力只收紧到 ≤20 字 / ≤3 句或 ≤30 字 / ≤6 句，取更严）+ **五轴优先级链**（态势＞强度＞理智＞体力＞存在感）。
  规则进 system（静态、吃前缀缓存）、数值与本段口径进尾部（每轮变）；三维全正常 → **零注入**。只给「AI 扮演」那个角色，没指定时只有单角色故事才给。
- **存在感正负各自封顶 ±5**：原来按当天**净额**夹，先被羞辱 −5 后被认可 +5 会抵成 0，一天两件事账面什么都没发生。
- **12 个类型补口径**：`KindSpec.hint` 一个字段（`被当众羞辱（当着人下不来台）`），归类不再只靠名字猜；口径里**不带数字**（测试盯着）。
- **普通的一夜 +10 体力**：模型不用写这一行，没被「睡好/熬夜」点名的角色按自然恢复算（原来普通一夜是 0，体力单向贴地）。

**⑦ 工程**：「构建时间」不再卡在改 `build.rs` 那一刻（`cargo:rerun-if-changed=build.rs` 让 `DW_BUILD_TS` 永远不更新，已删掉）。
文档侧修掉一个**口径错误**：3.11~3.12 写的「133 个已注册 / 25 个未注册」是数错了（把子模块里的标注当成没进 handler），
实测 `#[tauri::command]` **160** 处、`generate_handler![]` 注册 **159** 个，唯一没注册的是故意的 `get_api_key`（见 [E-DOC-08](错误合集.md)）。

**验证**：`cargo test --lib` **537** 项（**515** + 22 `#[ignore]`）· 前端 **184** 项（**22** 个文件）· `npx tsc --noEmit` 0 错 ·
`npm run doclinks` 43 份 md / 259 条链接 / 0 断链 · MSI 反解出的 `app.exe`（25,876,480 字节）FileVersion 是 **3.13.0**（`app_lib.dll` 不带版本资源，与 3.12 一样）。

**发布**：三处版本号 3.13.0；MSI **9,715,712** 字节（sha256 `3f3d26aaed5e6f2f9747aa8f5e08d727c68ce6aa1f3f2dcf721946757326690f`）、
便携 zip **8,336,946** 字节（sha256 `abf6758963f6de5cf26e677ed09e02281f3fb29eafdada76768a100f872902b2`）、
`SHA256SUMS-3.13.0.txt` **201** 字节（无 BOM、CRLF；自身 sha256 `2159d0a80bd63707406a71fcff2874a451e0dffce0e8ff2777ff82bd60991ddf`）；
便携版内 `Story-Weaver.exe` **25,876,480** 字节 + `README.txt` **2,376** 字节。与 3.12.0 相比：MSI **+45,056**、zip **+41,898**。

**待做（这一版明确留下的，都已进 §二）**：~~低体力影响"做得到做不到"~~ / ~~伏笔扫描 v2~~ / ~~CSP 去掉 `unsafe-inline`~~ —— 三条都在 **3.14 做完了**（见下一节）。
`portrait://` 自定义协议 · 云端那档语义扫描仍未接。**不做的**（§2.2）：自动下载/启动 Ollama、模型列表发现。


### 2026-11-03 ~ 11-04 体力管「做不做到」/ 伏笔扫描 v2 / 失败重试 / 首页收尾（**v3.14.0**）

**① 数值：体力开始影响「做得到做不到」**（`characters.rs`，表现层）。
- `STAMINA_PLAY[0]`（0-19）补：**力气活做不干净** —— 搬不动、扶不住、走两步就得停，硬撑会受伤；
  `STAMINA_PLAY[1]`（20-39）补：重活**借力或开口求人**。
- `performance_rules()` 加两条硬规矩：**正常以上不许无端写虚弱**、**不许一句「她突然有了力气」抹掉前面的疲惫**。
- 定性没变：**不改数值结算**、不加奖惩循环；规则仍进 system（静态），低体力那两句随 `perf_directive` 进尾部。

**② 伏笔扫描 v2**（`lib.rs::scan_foreshadow_local` / `foreshadow.rs`）。
- **一批两章 → 一批一章**：轮数 = 章数。原来两章一批时模型要自己判"这条属于第几章"，实测把「第 11 天」写成「第 11 章」；
  现在**章号由后端绑定**（`batch[0].id`），协议里不再写章号，模型写错也不影响。
- **前情摘要收窗**：全量日摘要 → **本批覆盖的天 + 往前 3 天**（`context_window`，`back=3`，含端点）。
  用户 11-02 的判断是对的：把整本历史塞进去，模型顺着故事往下读，「无」成了最省力的全局答案。
- **双规制**：本地模型走**单步**（只列 6~10 条候选、不判是/否）；两步式（先列细节 → 判「当场消化了吗」→ 只把「否」写成伏笔）留给云端。
  依据是实测：qwen3.5:9b / qwen2.5:7b、两个故事、四种措辞，「是」的出现率 **0/4** —— 一章之内绝大多数细节本就不会再出现，
  判「是」需要理解"同一场戏内的了结"，这个量级做不到；但它**找东西是准的**。曾试过给本地也上判据 + 四类清单，模型负担过大，已撤。
- **输出干净**：`scrub_actor_words` 机械剥掉「用户 / AI」（模型会写「用户提前准备好的申请材料」），顺手收拾「的的」；
  `parse_local_lines` **容忍漏写「伏笔」二字的 `〔…〕` 行**（剥括号后只要不是别的协议行就收下）。
- **排障出口**：`cargo test --lib print_scan_prompt -- --ignored --nocapture` → `.tmp/scan_system.txt`。
- **已知问题**：跨批候选其实没累积（`found_now` 从未写入）→ 见 §2.1 #18。

**③ 生成链路：失败会重试，半截不会丢**（`generate_stream.rs` / `export.rs` / `src/lib/failure.ts`）。
- **429 / 5xx / 网络错误 / 超时自动重试 3 次**，退避 **1s / 3s / 9s**；**只在还没吐出正文时**重试（开始流式后再重试会把同一段正文放两遍）。
- 失败后**保留已生成的部分**，末尾追加 `〔失败原因〕…` 再入库；前端 `failureOf` 渲染成红色小字、`stripFailure` 保证正文干净；
  **导出剥掉**（`export::strip_failure_note` —— 运维信息不进读者的稿子）。标记从原来的「（⚠ 本段生成未完成…）」换成这个，守卫测试同步改了断言。
- **思考型模型**：`think: false` 进主链路 body（原来 Qwen3 系会把 token 全写进 `message.thinking`，`content` 一个字节都没有）；
  `describe_empty_reply` 给出诊断（`done_reason=length` / 没对话模板），不再只报"没有输出"。
- 「测试对话」改走**原生 `/api/chat`**（兼容端点收不到 `think`），`num_ctx=4096` / `num_predict=256` / 超时 60s → **180s**。

**④ 时间线两处**（`timeline/node.rs` / `lib/timelineDates.ts`）。
- **插在第 1 天之前**：`parent_id` 为空时把**紧随其后的那个根**收到新节点下。原来什么都不做 → 新节点成了第二个根，
  药丸条只认"当前节点往上"的链，于是第 1 天插进去了却不在药丸里（树状图能看见，因为它画全部节点）。
- **开头那段也算空档**：`gapsOf` 补 `{from: 0, to: 第一个天}`（删掉第 1 天后能补回来）；空档不止一段时弹窗多一个下拉。
  末段仍不算（那是「+ 下一天」的事）。

**⑤ 首页与观感**。
- **首页不再显示"某部剧"的东西**：`DirectorPanel` 没开故事时只渲染外壳（300px 列 + 标题栏 + 一句提示），
  顶部「模型 / 导出 / 返回故事库」`currentStory &&` 才出现。原来首页是一屏「还没有角色 / 0 条关系 / 0/0 天有摘要」。
- **输入台底色** `T.panel` → `T.win`（与对话区同层），输入卡片自己留在浅一档的底上 —— 原来整条输入台比对话区亮，输入框反而糊在里面。
- **`App.tsx` 1255 → 981**：抽 `SnapshotPreviewModal`(114) / `ComplianceModal`(90) / `BranchDialogs`(125) 三个文件（四个弹窗）、
  `useFollowBottom`(62) / `useViewEffects`(73) 两个 hook；守卫上限 **1300 → 1000**（余量 19）。

**⑥ 生产 CSP**：`script-src 'self' 'unsafe-inline'` → **`script-src 'self'`**；`style-src` 的 inline 保留；
开发模式单独 `devCsp`（内联脚本 + `ws://localhost:5173`，给 Vite HMR）。安全审计 F-04 关账。

**⑦ 明确不做**：**章节版本历史 + diff**（2026-11-04 用户定）—— 从 §2.1 移进 §2.2。

**验证**：`cargo test --lib` **551** 项（**528** + 23 `#[ignore]`）· 前端 **192** 项（**23** 个文件）· `npx tsc --noEmit` 0 错 ·
`npm run doclinks` 44 份 md / **263** 条链接 / 0 断链 · `scripts\selfcheck\selfcheck.cmd` **15 项通过 / 0 警告 / 0 未测**（窗口标题「织梦机」，没去连 5173 → 用的是内嵌前端 —— 这条同时给 CSP 收紧兜了个底：脚本被拦死会白屏）。

**发布**：三处版本号 3.14.0；MSI **9,719,808** 字节（sha256 `6595342b3743be602f6ea84492a2506a0ab26b5d91bbbe660e69a20e87aa4418`）、
便携 zip **8,339,613** 字节（sha256 `fbad9791b73d7753ecd704b50306b6780359f60c26bf94ec71b665049a27a0c3`）、
`SHA256SUMS-3.14.0.txt` **201** 字节（自身 sha256 `be6e50070935ef9961a3c6c26a1be7a7f95b24383891873d9bc526736eb6d473`）；
便携版内 `Story-Weaver.exe` **25,893,888** 字节 + `README.txt` **2,444** 字节。
与 3.13.0 相比：MSI **+4,096**、zip **+2,667**、exe **+17,408**。自 3.13.0 起 **24 个功能提交 + 1 个修复 + 2 个文档同步**（修 bug 后重打，哈希已换）。

**待做（这一版明确留下的，都已进 §二）**：云端那档两步式扫描（协议/提示词/兜底解析都就位，差接）· 本地扫描跨批候选（§2.1 #18）·
`portrait://` 自定义协议 · 结构化抽取只覆盖关系类 · 命令白名单（做外部插件前必须补）。**不做的**（§2.2）：章节版本历史 + diff。


### 2026-11-05 ~ 11-09 立绘不再读整盘 / 日结抽新人物 / 插件只能调白名单 / 输入台改版（**v3.15.0**）

**① 安全：把"最宽的那条路"关了**（`portrait_protocol.rs` / `security_guards.rs` / `tauri.conf.json`）。
- `assetProtocol.scope = ["**"]` 下线 —— 它等于"webview 能读整个磁盘的图片/媒体"。3.11 的审计把它记成"可接受"，
  但实际需要只是"显示立绘"。
- 新协议 `portrait://localhost/<文件名>`：只认**文件名**（`/` `\` `..` `:` → 403，**percent-decode 之后**才检查），
  落点固定 `portraits_dir()`，读不到 404。
- CSP 的 `img-src` / `media-src` 换 `portrait: http://portrait.localhost`；`assetProtocol` 与 `protocol-asset` feature 一起删。
- `security_guards.rs` 把这三件事钉成测试（谁加回来谁红）。SECURITY.md §3.2 从"已接受的风险"改成"已关闭"。

**② 安全：命令面三件**（`command_registry.rs` / `lib.rs::confirm_destructive` / `lib/pluginCommands.ts`）。
- **命令登记表**：160 条已注册命令逐条登记 + 分类（Read / Write / Sensitive / Credential / Dev），
  测试要求与 `generate_handler![]` 逐条一致、敏感命令必须标 `Sensitive`。
- **四条不可逆命令改弹原生对话框**（`delete_story` / `rollback_snapshot` / `purge_temporary_snapshots` / `delete_branch`）——
  网页 confirm 挡不住注入脚本，系统对话框才行。
- **插件命令白名单**：插件不再能 `import { invoke }`，只给 `host.call`，13 条白名单（`ollama_*` 4 + `generator_*` 9），
  表外抛错并列出可用命令；守卫扫插件目录不许碰 `@tauri-apps/api/core`。

**③ 日结顺手抽「新东西」**（`evolution/new_entity.rs` / `timeline/day_close.rs` / `views/ProposalsPage.tsx`）。
- 六种协议行：〔新角色〕〔新地点〕〔新术语〕〔世界观〕+ 〔改角色〕〔改设定〕；一天最多 6 条、每种 2 条。
- **必须先喂【已有角色】【已有设定】清单** —— 不喂时 deepseek-flash 一条都不写（它没法判断谁算"新的"，E-AI-37）。
- 只入队不落库；`same_entity` 只并**尾缀变体**（王阿婆=阿婆，「阿婆的儿子」不算）；被拒绝过的变体不再重提；
  置信度按"当天被提几次"给（0.55~0.85）；「改」只改一句话设定且要求唯一命中。
- 提案页：新增类有图标标题、类型筛选、「确认新增 / 忽略」；日结抽到东西时左侧红点立刻亮；日结被跳过也会说一句。

**④ 伏笔：云端那一档接上了**（`lib.rs::scan_foreshadow_cloud` / `cloud_scan_system_prompt`）。
- 与本地共用 `scan_foreshadow_core`（分批 / 前情窗口 / 解析 / 去重 / 进度），差别只有"调谁 + 哪份提示词"。
- 两步式提示词给云端（一步列细节标 `→ 是/否`，二步只把「否」写成伏笔）；结果 `source=cloud`；每章一次请求、花钱。
- 修掉「跨批候选从未累积」：`accumulate_prev_found(prev, seen, cap)`（去重 + 最近 10 条），2 条测试。

**⑤ 图床白名单 + 坏图不 panic**（`generator_cloud.rs` / `image_stamp.rs`）。
- `portrait.cloud_download_hosts`：命中白名单的跨源 host 才带鉴权；**不解除本机/内网禁令**。
- 解码前 `image::Limits`（16384×16384）；坏字节 / 截断 / 伪造 IHDR 只报错；`image_size()` 对坏文件返回 (0,0)。

**⑥ 输入台改版 + 观感三件**（`views/StoryInput.tsx` / `hooks/useSoftScrollbar.ts`；当时的全局样式在 `App.tsx`，2026-11-28 已迁入 `src/global.css`）。
- 底栏工具收进「＋」上拉框（Portal / 竖排 / 用户定顺序）；旁白对话合成 `⇄`；Token 圆环；圆形提交；外层去底色。
- 滚动条平时隐形（`scrollbar-color` + 3 秒淡出 + 条件渲染重试）；危险按钮 `.btn-press`（28 个）；全站 `tabular-nums`。

**⑦ 工程**：`App.tsx` 981 → **803**（拆回顾弹窗 / 故事动作 / 扮演默认值，上限 1000 → **900**）·
`timeout_tests` 超时链路自动化 · 日结写请求快照 · 进程 `ExitRequested`/`Exit` 记进启动日志 ·
`src-tauri/.taurignore` 治 `tauri dev` 的 EBUSY · sqlx 0.8 → 0.9（134 处 `AssertSqlSafe`）。

**验证**：`cargo test --lib` **586** 项（**563** + 23 `#[ignore]`，41 个模块）· 前端 **197** 项（24 个文件）·
`npx tsc --noEmit` 0 错 · `npm run doclinks` **45** 份 md / **267** 条链接 / 0 断链 ·
`App.tsx` **803** 行（`lines()` 口径，上限 900，余量 97）· `scripts\selfcheck\selfcheck.cmd` 用 **3.15.0 的 exe** 跑：
**15 项通过 / 0 警告 / 0 未测**（`class=Tauri Window` 标题「织梦机」1295x837，假监听器 0 次连接）。

**发布**：三处版本号 3.15.0；MSI **9,641,984** 字节（sha256 `d26d7626b59cc1a114e6509e5c93fa0f7d52f65466ca34362c7b56790570fa1a`）、
便携 zip **8,265,010** 字节（sha256 `3fb4f3e7002bbd2dc0f87a3c65c154f4e22c00071e214b946e074691af06f8c9`）、
`SHA256SUMS-3.15.0.txt` **201** 字节；便携版内 `Story-Weaver.exe` **25,639,936** 字节 + `README.txt` **3,241** 字节。
与 3.14.0 相比：MSI **−77,824**、zip **−74,603**、exe **−253,952**（`assetProtocol` 与它的 Tauri feature 一起删了）。
**tag 未打、Release 未建**（tag 目标 = 打 tag 那一刻的 HEAD）。自 `v3.14.0` 起 **39 个功能 / 修复 / 重构 + 1 个补漏修复**，其余是 6 个依赖升级、5 个 dependabot 合并与文档 / 版本号同步。

**这一版留下的**：外部插件的"按能力域授权"（§2.1 #13 的后半段）· 主窗口命令面仍全开放（框架层收不窄）·
本地扫描判别力（~27B 才勉强稳）。**不做的**（§2.2）：章节版本历史 + diff、剧情分支预测、自动下载/启动 Ollama。

---

### 2026-11-10 ~ 11-14 角色视角 / 双池对比 / 能力域授权 / 命令面审计（**v3.16.0**）

3.15 的发布说明把「外部安装的插件」与「主窗口命令面」列进了"下一步"。这一轮把**能做的两件**做完了，
并且明确写下**做不了的那部分**（免得下次又拿它当欠账）：

**① 插件按能力域授权**（`lib/pluginCommands.ts` / `lib/pluginInvoke.ts` / `PluginsPage.tsx` / `types.ts`）。
- 3.15 是"全局一张 13 条白名单" —— 任何插件都能调表里任意一条（立绘插件能改 Ollama 配置，反之亦然）。
- 现在每条命令归属一个域（`ollama` 4 条 / `portrait-gen` 9 条），插件在 manifest 的 `caps.commandCaps` 里**显式声明**；
  宿主 `makePluginCall(d.id, caps.commandCaps)` 把声明的域**烘进闭包**，基础 `hostData` 的 `call` 是**默认拒绝**的兜底。
- 拒绝分两种，文案说清原因：表外（`插件不能调用「delete_story」：它不在插件命令白名单里…`）、
  没声明域（`插件「portrait-gen」没有声明能力域「ollama」…`）。
- 三条守卫（`tests/pluginCaps.test.cjs`）：表自洽（有域 / 有 `why` / 不重复 / 每域至少一条）、
  **按插件扫源码**比对真实 `call("…")` 与声明的域（多调 / 少声明 / 声明了不用都红）、
  宿主不许退回 `call: pluginCall`（那等于绕开能力域）。

**② 命令面审计**（`tests/commandSurface.test.cjs`）—— 这一条是为"框架层收不窄"补的着力点。
- 159 条注册命令逐条比对"有没有消费者"：前端字面量 `invoke` / 插件白名单 / 动态调用登记 / 已知未用登记。
- **新增一条没人调的命令就红**；反向也查（前端调了却没注册）；已知未用清单**过期**（命令已经有人用了）同样红。
- 现状 18 条不在字面量里，逐条有了归属：10 个 `dev_*`（release 里 `#[cfg(not(debug_assertions))]` 直接返回错误）、
  3 个 `export_story_*`（`useStoryActions.ts` 用 `cmd` 变量拼）、5 个走插件白名单。
- 顺手把审计揪出来的 `portrait_update` **删了**（界面早就改走 `portrait_update_params`）：handler / 登记表 / 实现一起删，
  注册数 **160 → 159**、标注 **161 → 160**；两个守卫（登记表逐条一致、命令面审计）同时验证过。

**③ 明确不做的**：给主窗口加"按命令的 ACL"。Tauri 2.12 **确实支持** app 级权限（`tauri_build::AppManifest::commands`
能自动生成 `allow-<命令>`，capability 引用才放行）—— 但主窗口**需要 159 条**里它真用的那 141 条，
ACL 只能挡住"UI 不用的那些"（就是上面 18 条：10 条已由 `dev_*` 运行时守住、3 条动态、5 条插件用）。
**收益接近零、风险是漏列一条就静默 500**。真正要收窄的是"同一个窗口里别跑不受控的脚本"（红线 3 + CSP），
以及外部插件走**独立 webview + 独立 capability**（这才是隔离，不是授权）。

**⑤ 按配对静默（2026-11-11，选项 A）**：演进本来就只读「这一轮」（天然隔离），A 只补**归属** —— 关系提案在界面上按「这一对」筛（`lib/pairScope.ts`：关系端点命中、顺序无关；没指定扮演者不筛；非关系类照常显示）。**不用改表**：`target_id` 就是 `relations.id`，两端是角色 id，端点直接可查。记忆卡的归属在上一格已做。**不做**：跨轮/跨天的 B、阶段推进的 C —— 2026-11-13 用户定，都删掉（要额外调模型、持续花钱）。

**⑥ 双池对比预览（2026-11-13）**：参数页与开发者工具各挂一个 `views/PromptPoolCompare.tsx`，调 `preview_prompt_pair`（只读、不调模型、不写库）把同一份数据按**全局视角**和**角色视角**各拼一遍 system，独立成一个 tab（参数页在 JSON 之后、开发者工具在右侧页签最后）；tab 里**顺序是：说明卡 → **通用段（两边一样的规则只显示一次）** → 两栏只放**有差异的段****（连续相同行压成「⋯ 省略 N 行」）（红删绿加，附「全局 N 字 → 角色 M 字 / +新增行 −删除行」），也能切「看两栏原文」。**2026-11-14 补**：尾部里**依赖视角的四块**（关系强度 / 角色属性 / 示例对话 / 关键记忆）也纳入对比（`generate_stream/tail_view.rs`，3 条测试），因为「记忆按角色」正是发生在尾部 —— 以前不在对比里等于验不了；其余尾部内容（当前模式 / 篇幅 / 约束 / 导演指令）仍不参与。

**④ 依赖审计失败（2026-11-09 定时任务）**：`Security / Rust 依赖审计` 在 schedule 运行里红了，唯一 error 是
**RUSTSEC-2026-0459**（`libsqlite3-sys` 自带 SQLite 3.46.0 的 CVE-2026-119375：主库与 `-wal` 页大小不一致时
可能返回未初始化内存）。**升不动** —— 修复版 `libsqlite3-sys` 0.39 要 sqlx 换代，而 sqlx 最新仍是 0.9.0（固定 0.30）。
处理：① `db_guard.rs` 加运行期防线（打开库前比对页大小，不一致拒绝打开，4 条测试）；
② `deny.toml` 里为它写 `ignore`（原因 + "sqlx 升级后必须删"）；③ 顺手清理 5 条**已经不再命中**的 unic-* 旧 ignore
（tauri 换掉 urlpattern 后依赖图里没有 unic 了，cargo-deny 每次都在报 `advisory-not-detected`）；
④ `cargo update -p yoke-derive`（0.8.3 被 yank → 0.8.4）。
本地用 `cargo deny check advisories bans sources --all-features` 复跑：**三项全 ok**。

**验证**：`cargo test --lib` **590**（567 + 23；比 3.15 多 4 项，全在新增的 `db_guard`）· `npm test` **207**（**26** 个文件，+10 项）·
`npx tsc --noEmit` 0 错 · `npm run doclinks` 58 份 md / 286 条 / 0 断链。

---

**⑦ 角色视角（2026-11-10 ~ 11-14，这一版的主体）**：对话模式只给 AI 扮演角色该知道的东西 ——
她自己的卡、只 `from=她` 的关系方向、【你对面的他】一行；历史只留「旁白 + 她这一对 + 无标记老消息」。
**旁白模式一个字没动**；开关 `prompt.roleplay_scope`（`global` 可回退）。
- 消息打标：`messages.meta` 写 `ai_role` / `my_role`（零迁移）；
- 视角键是**配对**（`a×b` = `b×a`，`a×b` ≠ `a×c`），换扮演者弹提示；
- 关键记忆归属改**多参与者**（`characters: a,b`，老卡单值兼容）——顺带修了表白卡绕过归属写入的 bug；
- 关系行单独成【关系图谱】段；演进提案按配对显示。

**⑧ 双池对比（2026-11-13/14）**：`preview_prompt_pair`（只读、不调模型）把同一份数据按全局/角色各拼一遍，
参数页与开发者工具各一个 tab：通用段默认收起、有差异的段两栏、尾部（关系强度/角色属性/示例）单列、
关键记忆按**关系组**分组（可展开卡片正文），并带**漂移护栏**（拿最近一次真实请求的 `tail_block` 字数对照）。

**⑨ 工程与文档**：CI 新增 `test.yml`（前端 job = tsc + 224 项 + doclinks + build；Rust job = Windows 上 618 项）；
`security.yml` 补 `bans` 与 push 触发；新增「提示词拼接说明」24 份（8 个场景）+ 引用校验脚本（113 条「文件::符号」）；
文档大扫除（去重 / 归档 / README 601→478 行）。

**验证**：`cargo test --lib` **618**（595 + 23 `#[ignore]`）· `npm test` **224**（30 个文件）·
`npx tsc --noEmit` 0 错 · `npm run doclinks` **73** 份 md / **340** 条链接 / 0 断链 + **113** 条代码引用全对。

**发布（2026-11-14 已发布）**：三处版本号 3.16.0；tag `v3.16.0` 已推，Release 已建，三个资产校验通过；MSI **9,637,888** 字节
（sha256 `9553f66533b0025fe08a37577516364537acf574a2e52838278f91aae6151927`）、
便携 zip **8,260,599** 字节（sha256 `49044406b3cd88892061bd6248542814ce3df1b906b65a0ea811846dddcb6981`）、
`SHA256SUMS-3.16.0.txt` **201** 字节；便携版内 `Story-Weaver.exe` **25,597,952** 字节 + `README.txt` **2,746** 字节。
与 3.15.0 相比：MSI **−4,096**、zip **−4,411**（几乎没动：改的是提示词装配与界面，没有增删依赖）。
自 `v3.15.0` 起 **58 个提交**（含 8 个依赖升级）。发版说明见 [user/releases/v3.16.0.md](../user/releases/v3.16.0.md)。

---

### 2026-11-18 关键记忆搬进角色详情卡（弹窗）+ 时间线树状图撑高（**已发版（3.17.0）**）

3.16 把记忆归属改成了**多参与者**（`characters: a,b`），但界面还是时间线页底部那个**全故事平铺**的总面板 ——
看不出"这条是谁的"，双池对比里的「按关系组」也没有任何页面能看到。

- **入口搬家**：时间线页底部的面板删掉；改为**角色管理 → 角色详情卡 →「🧠 记忆（N）」**打开
  `views/MemoryModal.tsx`（`zIndex: 70`，压在角色弹窗 60 之上；是它的兄弟节点，**不能写进面板里** —— 那层有
  `overflow: hidden`）。弹窗按「含她的 / 全局（无归属）/ 其它关系组（折叠展开）」三摞显示。
- **只读感 + 小动作**：默认浏览（无表单），但「改 / 删 / 承诺徽标 / 导出」都留着 ——
  记忆卡会进提示词，错记必须能删；承诺徽标是三条结算路里的「界面」那条，丢了它「待兑现」就永远赖在提示词里。
- **导出按角色**（B 方案，先做验证可行性）：`memory_export` 多一个 `character` 参数，只写含她的卡、
  文件夹名带角色名；全局卡不算她的（要全量就不传）。
- **后端补数据**：`memory_list` 开始返回 `characters`（没有它前端根本分不了组）。
- **时间线**：树状图盒子改成 flex 吃掉剩余高度（底边距窗口约 22px，= 工作区底 padding），
  **不写 `calc(100vh - Npx)`** 魔法数；日历格子按用户要求**不动**，后面再设计。
- 分组纯函数在 `lib/memory.ts`（`groupMemories` / `splitGroups` / `countFor`），
  `views/KeyMemories.tsx` 降级为卡片列表（只渲染、不 invoke）。

**验证**：`npm test` **231**（+7 `memoryGroups`）· `cargo test --lib` **620**（+2 导出）· `npx tsc --noEmit` 0 错。

### 2026-11-18（晚）关键记忆按角色名渲染 + `ai_side` 方向 + 日摘要换行 bug（**已发版（3.17.0）**）

用户发现的问题：同一张卡给 AI 和给作者看的是**同一段文字**（`[用户] … [AI] …`），
而 `[用户]/[AI]` 是"当轮谁在操作"的标签 —— 换扮演者之后，同一张卡里的"用户"就指到另一个人身上了。

- **写卡即人名**：行首 `[用户]/[AI]` 换成人名，同时记 `ai_side: 夏婉琴`（写卡时 AI 演的是谁）。
  读出时 `body_for_view` 对老卡做同样转换；**只动标签、只动行首** —— 正文里的「我」「你」是台词，改了就不是原话了。
- **提示词**：表白行改成「顾宸熙向夏婉琴表白，被拒绝」；`她的话` / 「不要写成她已经答应」/
  「她真的改变主意」全部换成人名；承诺 / 牺牲 / 背叛的摘要把 `[名字]` 变成 `名字：`。
- **界面**：记忆弹窗正文按角色名显示（`lib/memory.ts::sidesOf`，口径与后端同）。
- **告白误判闸门**：日结 / 日摘要抽到的告白者 == `play.my_role`（用户侧）→ 丢弃 ——
  否则会多一张"她告白"，还会占住「一分支一条」的坑；顺带把日摘要那条路径补上归属
  （以前它的"她的告白"一直是全局卡，配对视角里看不到）。
- **修 `strip_confessions` 的换行**：`.join("\\n")` 是字面量反斜杠+n，日摘要会带 `\n` 两个字符、
  `〔新角色〕` 还会漏进摘要 —— 详见错误合集 **E-AI-38**。
- **第二轮（同日）**：表白卡摘要行改成 **`顾宸熙第 1 次向夏婉琴表白：…`**、她的告白卡改成
  `夏婉琴向顾宸熙告白：原话`（两张卡、日结/日摘要两条路同口径）；**只改新卡**，
  老卡的 `第 N 次表白：` 由读时兜底改写（文件不动）；卡片正文里的 `**加粗**` / `*斜体*`
  改用 `lib/rich.tsx::renderRich` 渲染（拆分逻辑在 `lib/richText.ts`，标记没配对就原样显示，不吞字）。
- **认知边界（2026-11-19，用户实测）**：AI 演的角色不知道"小明"的年龄，却精准说出了他的生日 ——
  因为角色视角下第三个人物**根本不在提示词里**。system 新增【已知与未知】（仅角色视角，紧跟【你对面的他】）：
  硬事实（年龄/生日/住址/家人/过去的经过）没写就不知道、被问到时用角色口吻说不清楚；环境与无名细节可即兴；
  导演指令例外。**旁白模式不加**（上帝视角本来就要编环境）。
- **双池对比的漂移护栏修口径（2026-11-19，用户实测报红）**：原来是"真实 `tail_block` **总字数**"
  比"预览**三块子集**字数"，两者不是一个口径，故事一大必然报警（实测 1273 vs 459/264 → 差 814）。
  改成**逐行核对**：预览里每一行内容必须出现在最近一次真实请求的 `tail_block` 里（段标题不参与，
  因为预览的标题是自己起的）；缺行才报，并把缺的那几行直接显示出来。逻辑在 `lib/promptDrift.ts`（6 项测试）。
  已知边界：这是**单向**检查（预览 ⊆ 真实），真实多给一行、预览少给一行抓不到 —— 那种靠 `tail_view_tests` 兜。

**验证**：`npm test` **254**（+6 `promptDrift`）· `cargo test --lib` **632**（+1 认知边界 +1 锁定测试）· `npx tsc --noEmit` 0 错。

### 2026-11-19 换故事焦点泄漏 + 分支立绘回退（**已发版（3.17.0）**，错误合集 E-UI-29）

用户报「角色绑了 3 张立绘，监视器角色卡显示不了；单独一张可以」。查下来**跟张数无关**，是两个独立问题：

- **焦点角色没随故事重置**：`enterStory` 清了 `charGraphRootId` 却没清 `focusCharId`；角色 id 每个故事各自从 1 开始，
  切过去就落到「同 id 的另一个角色」（往往没立绘）→ 当前角色卡显示的是别人。修：`enterStory` 补 `setFocusCharId(null)`。
- **建分支不复制立绘绑定**：`branch.rs` 复制 characters（新 id）/relations/world_settings/setting_snapshots，
  但不复制 portraits；立绘按 `character_id` 绑在 library.db → 一切到分支全空。
  修：`lib/portraitVariants.ts::boundForCharacter()` 先按 id、找不到按**同名角色**回退主线那份（只认同一个故事），
  监视器两处 + 角色页封面共用；回退时 `title` 注明「本分支没有立绘，显示的是主线的」。

**顺手核对的数据**：dev 数据根里唯一绑了 3 张的是 story 2「测试0」的夏婉琴（#1 生气 / #2 害羞 / #3 苦笑，三张 PNG 都能解码）；
用户一开始看到的是另一个故事的空白角色卡，属于看错了故事，不是数据丢。

**顺带（用户要求）**：点导航「演进提案」时顺手 `loadProposals()` 刷新一次，**重复点同一个入口也刷** ——
原来只有切视图时的 `useViewEffects` 会拉快照/审计/事件日志，**提案列表本身不拉**，
后台自动分析刚入队的新提案要等下次动作才看得到。守卫：`tests/navRefresh.test.cjs`。

**验证**：`npm test` **262**（+5 `portraitBind` +3 `navRefresh`）· `cargo test --lib` 632 · `npx tsc --noEmit` 0 错 · `npm run doclinks` 0 断链。

### 2026-11-19 首页改「启动台」（**已发版（3.17.0）**，用户给的参考页 `code.html`）

原来 `home` 视图**没有渲染分支** —— 打开软件只有一句「从左侧导航选择功能」的空白页。

- 新增 `views/HomePage.tsx`（124 行）：居中一列（max-width 560）——按本地时段问候（夜深了/早上好/中午好/下午好/晚上好），
  副标题带最近故事名、「继续创作 · {最近更新的故事}」+「＋ 新建故事」、「最近编辑」前 3 条（首字方块 + 起点 +
  相对时间 + 📜 有前史，hover 出「进入 →」）+「全部故事 →」；空态是虚线框。
- **数据只用 `stories`**（用户定"以故事列表为底座，读几个就数故事列表里有几个"）——不为了节点数去开每个 story.db；
  后端 `list_stories` 本来就 `ORDER BY updated_at DESC`，所以 `stories[0]` 就是"上次写的那个"。
- **管理动作仍留在故事列表页**（删除 / 补写前史 / 刷新 / 新建表单），首页只负责"接着干"，两页不重复。
- 配套：顶部标题行 home 时写「首页 / N 个故事 · 从上次停下的地方继续」；左上角 Logo 点击回首页；
  参考页同款动效（整页淡入 `.dw-page-in`、按钮/条目悬停上浮 `.dw-lift` / `.dw-recent`，类定义后来于 2026-11-28 迁入 `src/global.css`）。
- 纯函数在 `lib/time.ts`：`greetingFor()`（5 档）+ `relativeTime()`（刚刚/分钟前/今天/昨天/N 天前/上周/N 周前/月日/年月日，
  未来时间按"刚刚"、非标准时间戳给空串），8 项测试。
- **当日补②（错误合集 E-UI-31）**：从首页「继续创作」进故事**不再先闪一下时间线** —— `enterStory` 改成
  **数据备齐再切页**（以前第一步 `setView("timeline")`，天数/分支越多闪得越久，而且白渲染一遍最贵的时间线树）；
  首页等待期间显示「进入中…」并挡住重复点击。
- **当日补（排序语义，错误合集 E-UI-30）**：「最近编辑」原来按**创建时间**排 —— `stories.updated_at`
  建库之后再没人写（旧注释说"由别处维护"，那个别处不存在）。现在写/改消息时 `db::touch_story` 推一次，
  **进入故事不算**（用户定）；排序加稳 `updated_at DESC, id DESC`；前端切到 `home` 时 `loadStories()` 重拉。

**验证**：`npm test` **274**（+8 `homeTime` +4 `homeWiring`）· `cargo test --lib` **633**（+1 `touch_story`）· `npx tsc --noEmit` 0 错 · `App.tsx` **818 行**（上限 900）。

### 2026-11-19 大肥鱼图标集 v1：导航换线性图标（**已发版（3.17.0）**）

用户嫌 emoji 当图标不好看（字形随系统变、彩色、和深色主题不搭）。

- 新增 `src/components/icons.tsx`：**15 个手绘线性图标**（24×24 / 线宽 1.7 / 圆头圆角 / `currentColor`），
  **不引用任何图标库** —— 没有第三方许可问题，CSP 也不用开口子（内联 SVG）。
- 两个签名：`whale`（鲸）当左上角 Logo、`fish`（大肥鱼）当首页问候旁；`recall`（逆时时钟）给「回顾」按钮与弹窗。
- 替换范围（第一刀）：**左侧导航 12 个 + Logo + 回顾两处**；`toast` 的 ✅❌⚠ 与内容里的 emoji（📜 前史 / 🧠 记忆）**保留** ——
  它们靠颜色/形状表达语义，换成线性图标反而更吵。
- 画板：`docs/design/icon-set.preview.html`（先在这里画，满意了再进组件）；守卫 `tests/icons.test.cjs`。
- **许可（`4e05eee`，塘主自己提的）**：图标集（`src/components/icons.tsx` 里的路径与图形、`docs/design/icon-set.preview.html`）纳入 **CC BY-NC-SA 4.0**（`LICENSE-CONTENT` 列出），同一文件里的组件代码仍按 `LICENSE`（PolyForm Noncommercial）；README 徽章与 §十 许可表本来就覆盖"内容资产"。
- **第二刀（同日）**：**9 个页面标题**也换成图标 —— 时间线 / 角色管理 / 世界设定 / 历史章节 / 生成参数 /
  插件 / 合规与责任 / 数据管理 / 立绘素材；为「数据管理」补了 `database` 图标（16 个了）。
  弹窗标题（设置 / 记忆 / 检查报告 / 导出…）与按钮里的 emoji 暂不动。
- **第三刀（同日）**：**弹窗 / 区块标题**换掉 —— 使用前必读、许可协议、导出剧情（download）、插入事件（hourglass）、
  绑定角色（target）、表情标签 / 批量打标签（tag）、编辑生成参数（sliders）、导入立绘（upload）、加入分组（folder）、
  关键记忆（spark）、待确认设定 / 设定版本 / 审计日志 / 事件日志；图标集到 **23 个**（新增 download / upload / tag /
  hourglass / target / list / spark）。
  **按用户要求不动的**：放大镜与缩放（`🔍-` / `🔍+`、检查报告标题）、`🗑 删除`、toast 的 ✅❌⚠。
- **第四刀（同日）**：对话区 / 导演监视器 / 角色页 / 世界观 / 章节 的界面图标 —— `⏳ 插入事件`、`🎭 插入插曲`、
  `📝 日摘要`、`✏️ 编辑`、`🎬 导演监视器`、`🪪 当前角色卡`、`🕸 关系图谱`、`🧾 摘要管理`、`🧩 上下文概览`、
  `🎲 随机灵感`、`💾 保存角色`、`🧠 记忆`、角色卡统计（📖/💬/🖼）、世界观 7 个 tab（含 `⚠ 冲突检测` → `warn`）、
  `📚 导出全书`、顶栏 `📥 导出`；补 14 个图标（monitor/film/pencil/card/network/dice/save/message/map/package/
  bookmark/person/layers/warn），图标集到 **36 个**。仍不动：toast/setMsg 的状态前缀、`🗑 删除`、放大镜。
- **第五刀（同日，最后一批界面图标）**：世界观正文的 `📖 术语词典` 去掉（图标不往散文里塞）、
  提案页 `🧹 清理临时版本`（broom）与 `⏳ 临时`（hourglass）、立绘素材的 `🔁 重出这张`（refresh）、
  `ℹ️ 素材信息`（info）、`😀 表情差分`（tag）、`⌨️ 生成参数`（sliders）、`📤 导入本地`（upload）、
  角色/来源/排序/视图（users / list·hand·robot / sort / grid·columns·folder）、`⬇ 导出`（download）、
  生成参数的 `🔄 刷新记录`（refresh）、四个 tab（chart / file / code / shuffle）、`📐 估算校准` 与
  `📐 每日 N`（ruler）、`🧮 预算口径`（calculator）、`💡`（info）；补 13 个图标，图标集到 **49 个**。

**验证**：`npm test` **282**（+7 `icons`）· `cargo test --lib` 633 · `npx tsc --noEmit` 0 错 · `App.tsx` **822 行**（上限 900）。

### 2026-11-19 自检报告落盘修复（**已发版（3.17.0）**，错误合集 E-PROC-08）

3.16.0 发布说明里自己记的"已知小问题"：`selfcheck.cmd` 说「报告已保存」，`debug-diagnostics\` 里却没有文件。

- **根因两处**：① `$script:Buf = $null` 之后从没 new 成 ArrayList → 13 处 `if ($script:Buf) { Buf.Add(...) }` 全是死代码；
  ② 就算初始化，**空 ArrayList 在 PowerShell 里是"假"**，第一条加不进去就永远空。
- **修法**：Buf 初始化成 `ArrayList`、13 处守卫改成 `$null -ne`、**先写盘再宣布"已保存"**（失败打出异常）；
  脚本必须存 **UTF-8 with BOM**（5.1 读无 BOM 的 UTF-8 会把中文注释解坏 → 语法错误）。
- **实测**：跑一次自检 → `debug-diagnostics\selfcheck-20261119-232425.txt` **2372 字节 / 50 行**，15 项结果齐。
- **守卫**：`tests/selfcheckReport.test.cjs`（3 项，读源码）。

**验证**：`npm test` **285**（+3 `selfcheckReport`）· `cargo test --lib` 633 · `npx tsc --noEmit` 0 错 · 自检实跑落盘 2372 字节。

### 2026-11-19 尾部装配去重（**已发版（3.17.0）**，ROADMAP §2.1 #23 关闭）

双池对比的"尾部四块"原来**另抄一份**选择逻辑（`generate_stream/tail_view.rs`），与 `generate_reply_streaming`
各写一遍 —— 抄错就是"预览骗人"。2026-11-14 记的 3 处差异（只在 `@焦点` / 面板聚焦时暴露）这次一次清掉。

- `tail_view.rs` 现在是**唯一实现**：`TailCtx { branch, scope, ai_role, focus_role, panel_focus }`
  一次给全（结构体强制列出来，少传一个就编译不过，而不是静默改变提示词）；
  三个函数 `rel_strength_lines` / `char_stat_lines` / `example_dialogue`。
- `generate_reply_streaming` 里那三段内联选择逻辑（约 150 行）删掉，改成调这三个函数；
  `preview_prompt_pair` 也调同一套，`build_tail_scope_view` 只负责拼标题。
- 差异①（属性块先看 `focus_role`）、②（示例三级回落含 `panel_focus`）、③（台词取人）随之消失。
- 预览仍拿不到 `@焦点` / 面板焦点（请求瞬时态 / 界面瞬时态），传空串；**规则同源，剩的只是输入不同**，
  漂移护栏（逐行核对 `tail_request.tail_block`）继续兜底。
- 顺手：关系强度查询加 `ORDER BY r.id`（原来真实侧没有排序，行序不稳）。
- 测试 +2（`tail_view_parity_tests`：focus 收窄属性、面板焦点选示例）。

**验证**：`cargo test --lib` **636**（613 + 23）· `npm test` 288 · `npx tsc --noEmit` 0 错 · `cargo check` 0 error。

### 2026-11-20 双池对比验收时揪出的三个小毛病（**已发版（3.17.0）**）

用户按 #23 的验收流程跑「测试1」时发现：**关系强度整块不见了**、护栏"没绿也没红"、台词口径里有空箭头。

- **关系强度/示例对话"消失"**：尾部区只渲染了 `tailDiff.differing`，而这两块在两个视角**完全一样**，
  被 `compareSegments` 归进 `common` —— 于是压根没画（数据没问题，是界面没显示）。现在单列
  「两边一样的尾部块（所以不并排）」并默认展开。错误合集 E-UI-32。
- **护栏只在失败时报红**：通过时什么都不显示，用户不知道到底核没核。现在通过会出绿条
  「逐行核对通过：预览尾部的 N 行都能在最近一次请求 #id 的尾部里找到（真实尾部 M 字）」；原有报红逻辑不变。
- **台词口径空箭头**：`perf_directive` 对"偏高/很高"的体力、存在感会拼出 `体力 偏高(63) → ` 半截行
  （`STAMINA_PLAY` / `SCREEN_PLAY` 这两档文案本来就是空串）。改成**文案为空就不拼**，+1 测试。错误合集 E-AI-39。
- 顺手：对比面板标题的 `🔀` 换成图标集的 `shuffle`；`promptDrift.ts` 的注释改成"同源"口径。
- **补说明（`b416746`）**：尾部标题下注明「下栏有差异时：左＝全局视角 ｜ 右＝角色视角；角色视角下属性/示例只给她自己，`@焦点` 不会把别人的带进来」，护栏绿/黄条写明「对照栏：角色视角 / 全局视角」——用户实测把"全局栏=顾、角色栏=夏"误判成失败。

**补充（同日，用户跑用例 2/3 时暴露）**：带 `@` 的那一轮护栏必红、数据改过也红 —— 都是"对照物"的问题，不是逻辑漂移。

- **预览复现最近一次请求的 `@焦点`**：`preview_prompt_pair` 从 `debug_requests.user_text` 解析 `@`（`prompt::focus_of`，
  与前端 `useGeneration` 正则同规则），传给 `build_tail_scope_view`，并返回 `last_focus` 给界面标注
  「尾部的 @焦点 跟随最近一次请求」。这样带 @ 的轮次预览与真实选人一致，护栏不再假红。
- **护栏区分"硬缺失"与"数据变过"**：整行比会把"日结/表演标签改了状态"误判成漂移。现在名字前缀
  （`- 夏婉琴` / `- 夏婉琴 → 顾宸熙`）在真实里对得上、只是数字/状态不同 → 记 `stale` 出**黄条**
  （"不算预览出错"）；只有名字都对不上才出红条。`promptDrift` +2 测试。
- 验证：`cargo test --lib` **637**（614 + 23）· `npm test` **290**。

**验证**：`cargo test --lib` **637**（614 + 23）· `npm test` **290**（+3 `promptCompare`，`promptDrift` 8）· `npx tsc --noEmit` 0 错 · `build` ✓ · `doclinks` 0 断链。

**追加（同日，用户发现「已压缩 65 天」）**：`phase_plan_stats` 的覆盖天数按**区间并集**算（原来逐条求和，
5 条「第 1~13 天」的重复段会被算成 65 天）。重复段本身是 2026-11-02 之前 `ignore_covered = true` 的遗留
（见错误合集 E-DB-22），**与多分支无关**（那 5 条 `branch_id` 全是 NULL）；用面板「清理重叠」即可。
验证：`cargo test --lib` **638**（615 + 23）。

**追加②（同日，用户发现主线 17 天却「未压缩 0 天」）**：统计口径改成"落在**本分支现有天**上"——
`covered_days` = 现有天 ∩ 覆盖区间并集（删掉的天不算）；`uncovered_days` = 现有天 − covered（**不管有没有日摘要**，
原来只数有摘要的，所以 14~17 天被当成不存在）；新增 `ready_days`（未覆盖且有摘要，真正能压的）与 `total_days`；
面板「N/M 天有摘要」改用后端数字（原来拿**全树** 36 天当分母）。错误合集 E-DB-23，测试 +2。
验证：`cargo test --lib` **640**（617 + 23）。

### 2026-11-20 发布 v3.17.0 的产物与验收（**已发布**）

- 三处版本号 → **3.17.0**（`package.json` / `tauri.conf.json` / `Cargo.toml`）。
- `npm run tauri build`：MSI **9,658,368** 字节
  （sha256 `0e2351678f1787d8c22fe99890db8d390857779ae3e6c9756a7979fbc7e5c2e1`）。
- `npm run pack:portable`：便携 zip **8,280,343** 字节
  （sha256 `1465a967b069bbc22bd0b2ebd2a8de641c5e15f3128ff8b141ffeab3de11ee78`），
  `SHA256SUMS-3.17.0.txt` **201** 字节（无 BOM）；包内 `Story-Weaver.exe` **25,602,560** + `README.txt` **3,010**。
- 体积对比 3.16.0：MSI **+20,480**、zip **+19,744**（+0.2%：内联图标组件 + 首页，没有增删依赖）。
- `selfcheck.cmd`（用这一版的 exe）：**15 项通过 / 0 警告 / 0 未测**，报告 **2,372 字节**真的落盘了
  （`debug-diagnostics/selfcheck-20261120-215507.txt`）—— 正好验证 E-PROC-08 的修复。
- 发行说明：[`docs/user/releases/v3.17.0.md`](../user/releases/v3.17.0.md)；
  `dist-package/`（gitignore）里备好 `RELEASE-v3.17.0.md` / checklist / `create-release-3.17.0.ps1`。
- 发布：`git push origin main` → `git push origin v3.17.0` →
  `create-release-3.17.0.ps1` 建 Release（**push 前先问塘主**）。

**验证**：`cargo test --lib` 640（617 + 23）· `npm test` 290 · `npx tsc --noEmit` 0 错 · `doclinks` 0 断链 · 自检 15/0/0。

### 2026-11-23 图标集创作说明与复核脚本（**已发版（3.18.0）**）

- 新增 `docs/design/icon-set-AUTHORSHIP.md`：作品名 / 作者（**塘主**，AI 辅助）/创作时间线（6 个提交）/设计规则/
  **50 个图标清单**/同一性哈希（v3.17.0 blob `FC95E2…58C8`，13,595 字节）/复核命令/与参考页的关系/
  公开披露（CC BY-NC-SA + v3.17.0 Release，已做）。
- 新增 `scripts/verify-icons.mjs`：核对「50 个名字 ↔ path ↔ 清单」、确认没引入图标库、打印 sha256；`--json` 供打清单。
- 新增 `tests/iconsManifest.test.cjs`（3 项）：清单与代码漂移就红。
- **数字订正**：图标实际是 **50 个**（此前 README/Release 正文/便携版 README 写成 49，第五刀时算错）。
  Release 正文与便携 zip 暂不改，随下一版一起更正。
- 验证：`npm test` **293**（+3）· `npx tsc --noEmit` 0 错 · `doclinks` 0 断链 · `node scripts/verify-icons.mjs` 全绿。

**测试补强（同日，按审计结论「缺界面渲染 / 缺整条真实上游链路」）**

- **上游契约回放（P3，Rust）**：把主链路里"字节 → 按行切"的缓冲抽成 `LineBuffer`（**唯一实现**，`generate_reply_streaming`
  与测试共用），新增 `stream_replay_tests` **8 项**：任意字节切块（1/2/3/5/7/13…）正文与 usage 一致、
  字符跨块不丢字、半截 JSON 保留已收增量不 panic、尾行无 `\n` 也 flush、坏行只丢自己不拖垮流、
  NDJSON 回放（usage 在 `done` 块）、两种协议不串读；外加 `real_deepseek_stream_smoke`
  （`#[ignore]`，要 `DREAMWEAVER_SMOKE_API_KEY`，发版前手动跑，验证真上游的流能被同一解码器吃下去）。
- **界面渲染（P1，零依赖）**：`tests/uiRender.test.cjs` **5 项**，用 `react-dom/server` 渲染
  HomePage（空态 / 最近编辑只 3 条）、StoriesPage（空态）、MemoryCards（`**加粗**`/`*斜体*` 成标签、星号不裸露）、
  Icon（内联 `<svg>`，不是 emoji）。编译范围同步扩到 3 个纯展示视图 + `icons.tsx`（`tsconfig.split.json`）。
- **没做（下一包）**：jsdom + Testing Library 的点击/输入/弹窗开关；E2E（Playwright）。
- 验证：`cargo test --lib` **648**（624 + 24）· `npm test` **298**（42 个文件）· `npx tsc --noEmit` 0 错。

**交互层（同日，P2：jsdom + Testing Library）**

- 新增 devDeps（5 个）：`vitest` / `jsdom` / `@testing-library/react` / `@testing-library/dom` / `@testing-library/user-event`（`npm audit --omit=dev` 0 漏洞）。
- `vitest.config.ts`（jsdom 环境，仅收 `tests/ui/**/*.test.tsx`）+ `tests/ui/setup.ts`（mock `@tauri-apps/api/core` 的 `invoke`、每例后 `cleanup()`）。
- `tests/ui/interactions.test.tsx` **10 项**：首页「继续创作」回调/防连点/恢复、最近编辑第 2 条；侧栏切页、**重复点「演进提案」每次都刷新**、Logo 回首页；记忆弹窗 ✕ 关闭、「其它关系组」折叠展开；双池对比绿/黄/红三色护栏。
- `npm test` 变成两层（node:test → vitest）；另留 `test:unit` / `test:ui` 单独跑。CI 的 `web` job 不用改（跑的就是 `npm test`）。
- 没做：Playwright E2E（真窗口 + 真 IPC），暂不排期。

验证：`npm test` **308**（298 + 10）· `cargo test --lib` 648（624 + 24）· `tsc` 0 错 · `build` ✓ · `doclinks` 0 断链 · `npm audit --omit=dev` 0 漏洞。

**依赖审计补丁（同日晚，Security 定时任务报红后）**

- **RUSTSEC-2026-0592**（`url` 2.5.8 的 `Url::origin` 在嵌套 `blob:` URL 上栈溢出）：升到 **2.5.9**
  （`cargo update -p url --precise 2.5.9`，`form_urlencoded` 顺带 1.2.3）。
- **RUSTSEC-2026-0594**（`cookie` 私有 cookie nonce 在 fork 进程里可能重复）：升到 **0.18.3**。
  按 advisory，只影响"会 fork 的 Unix 应用"，Windows 单机不受影响 —— 但能升就升，不加 ignore。
- 无代码改动，`cargo test --lib` 仍 648（624 + 24）。

### 2026-11-25 输入台「＋」上拉框重排版（**已发版（3.18.0）**）

用户给了参考图（设置弹窗那种「标题 + 说明 + 右侧控件」），要求按钮后置、一行一个、分类管理。

- **结构**：四组 **回复**（长度 / 时段）/ **上下文与回忆**（记忆 / 回顾）/ **导演**（导演指令 / 账本 / 剧情约束，仅对话）/
  **内置**（敏感词过滤，只读）；每组一张小卡片、组标题在外，行间 1px 细线。
- **每行**：左标题 12.5 + 灰说明 10.5，控件靠右（开关 / `<select>` / 按钮）；展开区（导演输入、账本、约束输入）
  挂在**所属行下面**，不再是列表末尾的独立块。
- **长度**从"点开向上弹的菜单"改成**右侧 `<select>`**（简单 · 精简 / 详细 · 展开），说明写在行内；
  删掉 `showLenMenu` 状态与"点外关闭"的 effect。
- 行为一行没改：闸门锁定仍可点（提示原因）、账本不跟闸门锁、回顾 chips 单天可取消、敏感词只读常开。
- 实现：`StoryInput.tsx` 里新增本地组件 `ToolsSection` / `ToolsRow`（约 +45 行），抽屉重排；文件 668 → 730 行。

**验证**：`npm test` 308（298 + 10）· `cargo test --lib` 648（624 + 24）· `tsc` 0 错 · `build` ✓ · `doclinks` 0 断链。

### 2026-11-27 依赖许可门禁（Rust + npm，**已发版（3.18.0）**）

审计结论：**当前依赖里没有 GPL/AGPL/LGPL/SSPL/CDDL/EPL/EUPL**，可以加一道门把"以后混进来"挡住。

- **Rust**：`deny.toml` 新增 `[licenses]`（cargo-deny v2）——白名单只放行
  `0BSD / Apache-2.0 / BSD-3-Clause / BSL-1.0 / CC0-1.0 / MIT / MIT-0 / MPL-2.0 / Unicode-3.0 / Unlicense / Zlib`；
  `[graph] targets` 仍是 Windows，避免 Linux-only crate 的假阳性；`private.ignore = true` + `src-tauri/Cargo.toml`
  的 `publish = false` 让工作区自身（PolyForm）不参与判定。
- **现状（Windows 构建图 366 个 crate）**：MIT OR Apache-2.0 系 182 / MIT 68 / Apache-2.0 OR MIT 35 / Unicode-3.0 18 /
  MIT/Apache-2.0 13 / Unlicense OR MIT 9 / **MPL-2.0 5**（`cssparser`、`cssparser-macros`、`dtoa-short`、`option-ext`、`selectors`，
  都以未修改的构建产物形式进包，文件级 copyleft 不触发）/ 其余为 BSD/Zlib/ISC/0BSD/BSL/CC0/MIT-0 组合。**0 个 GPL 系**。
- **npm**：新增 `scripts/check-licenses.mjs`（零依赖）扫 `node_modules` 的 SPDX 表达式，白名单同上 + `BlueOak-1.0.0`；
  命中 GPL/AGPL/LGPL/SSPL 或不在白名单的许可就红。`npm run licensecheck` 当前 **92 个包全绿**
  （MIT 77 / Apache-2.0 10 / BSD-2 2 / MPL-2.0 2（`lightningcss` 构建期工具）/ ISC 2 / BSD-3 2 / BlueOak 1）。
- **CI**：`security.yml` 的 cargo-deny 检查加 `licenses`；npm job 加 `npm ci` + `npm run licensecheck`。
- **专利条款怎么看**：Apache-2.0 与 MPL-2.0 都带**明示专利授权**（允许、且对我们有利，不是"专利陷阱"）；
  MIT / BSD / ISC / Zlib 没有明示专利条款，但也不限制我们分发。真正要躲的是 GPL 系（传染）和 SSPL/BUSL（商用限制）。
- **本地跑**：`cd src-tauri; cargo deny check licenses` · `npm run licensecheck`（CI 同款）。

### 2026-11-28 keyring 诊断 + 依赖升级收尾

- **依赖升级已合并（#29）**：keyring 2.3 → 4.2（`delete_password` → `delete_credential`）、reqwest 0.12 → 0.13
  （关 default features，走 native-tls，避开 aws-lc 编译链与 ISC 许可）、tauri 2.12.7 / sqlx 0.9.1 /
  tauri-plugin-log 2.10.2 / uuid 1.29.3。npm-dev 组已随 #25 合并。
- **`keychain.rs` 加诊断**：`set / get / delete` 各打一行 stderr，例如
  `[keyring] save OK · account=openai_api_key`、`[keyring] delete OK · account=openai_api_key · 本来就没有（NoEntry）`。
  **只打账号名与结果，绝不打印 key**；dev 模式的控制台和日志文件都能看到（tauri-plugin-log 接管 stderr）。
- **三个实例同开的风险**：dev 用 `src-tauri/target/debug/data`，安装版 / 普通 exe 默认用 `%APPDATA%\com.guchenxi.story-weaver`，项目根 `data\` 仅在显式设置 `DREAMWEAVER_DATA_DIR` 时使用；若把多个实例指到同一数据根，SQLite 并发写会抢锁，测设置类问题只留一个实例。
- 验证：`cargo test --lib` 648（624 + 24）· `cargo deny check licenses` ok。
- **文档同步（2026-11-28）**：测试用例 / 开发流程 / 开发规范 / SPEC / UI_TREE / SECURITY / README 的计数与许可门禁口径对齐（前端 **308** / Rust **648**）。
- **贡献政策（2026-11-28）**：确定「**不接受代码 PR、只收 issue 文字建议**」；新增 `CONTRIBUTING.md`（含 BDFL 治理与"想法可自由采用"）、`TRADEMARK.md`（名称/Logo 保留，fork 改名换图标）、`docs/legal/CLA-TEMPLATE.md`（**备用，未启用**）、`.github/pull_request_template.md`（先说清不合并）；`LICENSE` / `LICENSE-CONTENT` 未改。


### 2026-11-30 关系档位只给当前档（**已发版（3.18.0）**）

- **问题**：`system_prompt` 里三处图例（数据字典的强度 5 档、关系态势的 3 档、配合度的 5 档态度）把**所有档位**都列了出来，
  而模型每轮只需要演"当前那一档"。等于让它读四段用不上的描述，还要自己比对当前是哪档。
- **改法**：静态段只留**总则 + 跨档通用的硬规则**；当前档的「怎么演 / 配不配合」写进尾部【数值与当下】的关系行，并**去掉数值**：
  `关系「亲近」——…；态势「稳定」——…；配合：…`。
  配合度里那条「强度 < 20 且对方提出亲密接触」同步改成「关系在『疏离』档」——尾部已不给数值，模型无法判断 `< 20`。
- **拆分**：检查功能仍用**完整 5 档**（`strength_legend_full()`）—— 它要拿"某条关系的描述"对照标尺，必须先有全表。
  生成与检查不能共用一份，`check_uses_full_legend_generation_uses_short_one` 守着。
- **实测**（同一真实请求，deepseek-flash）：
  关系档位那轮 15 轮，prompt **−7.4%**，输出字数 / 台词句数 / 超长违规率全部持平；
  配合度那轮 16 轮（含一条**请求型**输入，专门测"答不答应"），prompt **−1.7%**，「该拒绝时拒绝」的比例没变。
- **验证**：`cargo test --lib` **641** · `npm test` **313** · `tsc` 0 错 · `doclinks` 0 断链。
### 2026-11-30 拒绝与承诺判定接模型复核（**已发版（3.18.0）**）

- **三层**：词表放宽 → 本地护栏 → 模型判决。跟冲突共用同一条管道（`judge.rs` 按 `kind` 选 system 提示词）。
- **扩词**：原表只有 4 个精确句（「我不喜欢你」这类），现实里的拒绝几乎都漏。新增
  「我们不合适 / 你是个好人 / 对不起 / 别这样 / 算了吧 / 不可能的 / 现在不想 / 我不想」。
  漏判的后果不是"少一条记忆"，而是 `evolution.rs` 里「表白被拒 → 强度 −15」不成立，**关系白不动**。
- **护栏**（`rejection_is_valid`）：转述（「他说我不喜欢你」）/ 否定（「不是我不喜欢你」）/
  条件句（「如果你拒绝我」）三类零成本挡掉 —— 挡掉就不花模型的钱。
- **顺带修的真 bug**：新增 `strip_speaker()`。真实链路把这一轮拼成 `[用户] … [AI] …` 再交给规则引擎，
  而条件句检查写的是 `seg.starts_with("如果")` —— 被前缀兜住、**永远不成立**。
  `promise_is_valid` 从 2026-10-30 起一直受影响（E-AI-22 的"条件句"那半其实没真正生效）。
  修完补了回归测试 `conditional_guard_survives_speaker_prefix`。
- **承诺（promise，同日补）**：词表 8 个够宽、`promise_is_valid` 有 5 层护栏，但「反讽 / 决裂」
  （「我保证再也不理你」「我永远不会原谅你」）跟承诺**长得一模一样** —— 词表永远分不开，只能看语境。
  承诺只进记忆卡、不改关系数据，所以判 `no` / `unclear` 时**只摘掉这一条事件**，其它事件照常走。
- **judge 管道按 `kind` 选提示词**：conflict / rejection / promise 三套 system，加单测锁分支
  （选错不会报错，只会静默判错 —— 这种错最难发现）。
- **验证**：`cargo test --lib` **640**（+3）· `cargo fmt --check` 0。

### 2026-11-30 云端请求收敛：URL + HTTP 客户端（**已发版（3.18.0）**）

- **URL**（`dad23f9`）：6 处手拼 `format!("{}/chat/completions", base.trim_end_matches('/'))` 收敛到
  `api::chat_completions_url()`。尾斜杠、本地端口、多级路径（`/openai/compat/v1/`）有 4 条单测锁着。
  好处不是"整洁"，而是**将来接第二个协议时只改一处**（协议分叉的入口是这里 + `StreamProtocol`）。
- **客户端**：新增 `api::http_client()`（15s 连接 + 60s 总超时**兜底**），12 处 `reqwest::Client::new()` 全替换。
  要更长/更短的继续在 `RequestBuilder` 上叠 `.timeout()` —— 请求级覆盖客户端级，出图那几处 180s 的精度不变。
- **顺带挖出的洞**：`generate_stream.rs` 两处测试注释写着「守卫禁止 `Client::new()`（防无超时客户端回潮）」，
  但**那条守卫从来没存在过**。11 处照用，其中 **6 处连请求级 timeout 都没有**
  （`test_connection` / 求原谅 / 演进判定 / AI 校对 / 日摘要 / smoke 测试）——
  reqwest 默认无超时，上游半开时这些调用会**永久挂住**：界面只转圈，日志一个字没有。
- **真守卫**：`http_guard.rs` 扫 `src/**/*.rs`，非注释行出现 `Client::new()` 就红。
  负向实测过（注入必红、还原必绿）。
- **验证**：`cargo test --lib` **635**（+1 守卫）· `cargo fmt --check` 0。

### 2026-11-30 云端请求加固：关思考 + Retry-After（**已发版（3.18.0）**）

- **云端主链路漏关思考**（真 bug）：`thinking: disabled` 原来只有 Ollama 那支有（`think: false`），
  云端 body 一个开关都没有 —— 思考型模型会把 token 全写进 reasoning、`content` 恒空，
  界面表现就是「AI 返回空内容」。现在云端也发了，由 `model.disable_thinking` 控制（**默认 true**）。
- **测试连接也漏了**（必现）：`max_tokens: 20` + 没关思考 → 思考型模型 20 token 全进 reasoning，
  `content` 空 → **key 明明是好的却报失败**。已关。
- **`model.disable_thinking`**：默认 `true`。为什么需要开关：`thinking` 是 DeepSeek 系扩展字段，
  **OpenAI 官方对未知参数返 400**。设置页「测试连接」右边有勾选框（随「保存设置」落库）。
- **429 优先听 `Retry-After`**：以前固定 1/3/9s；现在先读响应头（只认秒数，HTTP-date 要时间库、项目没有），
  最多等 60s，读不到再退回固定退避。注意：读 header 必须在 `resp.text()` **之前**，那个调用会消费 response。
- **验证**：`cargo test --lib` 新增 2 条（`retry_after_parses_seconds_only` / `disable_thinking_defaults_true_and_can_be_turned_off`）。

### 2026-11-30 配色收尾：提醒条变体 + 阴影/遮罩 token（**已发版（3.18.0）**）

- **原则定死**：变体**只收有第二处在用的**，不是"值像不像"。判断标准写进 `DESIGN.md §3.4 / §6`。
- **提醒条**：红 `.4`（4 处）→ `T.dangerLineMid`、红 `.55`（4 处）→ `T.dangerLineStrong`。
  其余 12 个变体各 1 处，**保留裸值并登记**（每处调的手感，收 token 只是搬家）。
- **阴影/遮罩**：扫出 15 种 `rgba(0,0,0,X)` 共 55 处。遮罩 `.55`（12 处）→ `T.scrim`；
  主弹窗阴影 `0 30px 80px rgba(0,0,0,.6)`（11 处）→ `T.shadowModal`（**收整条**，只收颜色等于没收）。
  其余 20 种各 1~2 处保留。顺带纠正旧文档「30+ 处」→ 实测 55 处，且 `.55`/`.6` 用途不同（遮罩/阴影）。

### 2026-11-30 演进事件加模型复核（**已发版（3.18.0）**）

- **架构换层**：关键词表**提候选** → 模型**判 `yes` / `no` / `unclear`** → 只有 `yes` 才生成提案。
  当天分三批铺开：先 `conflict`（E-AI-40 的现场），再 `rejection`、最后 `promise`；
  **`acceptance` 不动**（有专用护栏、只在关系跃迁里用，用户拍板）。
- **为什么不让模型"重新分类"**：判断题比分类题准（选项少、边界清），而且不会把 conflict 判成 rejection
  导致提案类型漂移、用户困惑。模型只回答"这算不算"。
- **`unclear` 必须有**：不给它这个出口，它就得在 yes/no 里硬选；而候选是关键词提的、带先验，
  它会偏 yes（"你既然问我，大概是吧"）—— 那等于没修。判 `unclear` 时**不生成提案**。
- **开关**：`configs.evolution.judge` = `model`（默认，用户定）/ `rules`（应急回退，= 11-29 之前行为）。
  不做成插件 —— 插件契约拿不到节点/关系/摘要这些内部数据，为一个实现细节扩安全契约不划算。
- **留痕**：新表 `evolution_judges`（node_id / kind / verdict / why / matched / model）。
  `no` / `unclear` 也记 —— "为什么这次没提案"和"为什么又提案"是**同一个需求**。
  界面在 `devtools → ⚖ 演进判定`（不进提案页，否则待确认列表里会混进一堆没通过的行）。
- **失败降级**：模型调用 / JSON 解析失败 → 回退关键词判定（当 yes），记录里 `model` 为空、界面标「回退规则」。
  判定崩了不能连提案流程一起崩。
- **提示词要点**（`evolution/judge.rs`）：temperature 0（同剧情要判出同结果）；必须**原样引用原文**；
  明确"身体原因拒绝亲近 / 害羞 / 撒娇 / 关心对方健康"都不算冲突；证据不足选 unclear。
- **验证**：`cargo test --lib` **633**（+4 judge 单测：JSON 宽容解析 / 非法值落 unclear / 三个输入都进 prompt）·
  前端 **312** · `cargo fmt --check` 0 · `doclinks` 0 断链。

### 2026-11-29 演进误判与日摘要阈值（**已发版（3.18.0）**）

- **冲突词表删「推开」**：节点 21 里「怕传染所以推开他」被判成「剧情出现冲突 → 强度下降」，
  冒出两条 66→56 / 51→41 的提案（用户实测）。词表因此 8 → 7 个强信号，补回归测试
  `push_away_is_not_conflict`。详见错误合集 **E-AI-40**（连带解释"拒过的提案又提"不是去重失效，是 rejected 不冷却 + 误判）。
- **日摘要自动阈值 10 → 20**（用户定）：触发方式是 `maybe_auto_day_summary`（每轮回复后，当天够量才生成）。
  日摘要是"最近 3 天之后"唯一的记忆来源，**不能关**；但一天十几句就发一次请求没必要。前后端两处默认值同步。
  （顺带确认：最近 3 天走**原文区**，日摘要本来就不进【前情提要】，不存在重复注入。）
- **清掉一处过时注释**：`generate_stream.rs` 引用了已不存在的 `timeline::PHASE_KEEP_RECENT_DAYS`；
  「最近几天不进前情提要」的正确理由在 `timeline.rs`（原文区），注释已改指那里。

### 2026-11-29 生成速度：先量再调（**已发版（3.18.0）**）

- **加了延迟打点**：`debug_requests` 补 4 列 —— `ttft_ms`（发请求→首个正文字符，含重试等待）、`total_ms`、`cache_hit_tokens` / `cache_miss_tokens`（DeepSeek 前缀缓存命中，其它通道恒 0）。回填走既有 `UPDATE ... last_insert_rowid` 那条路，不动三处 INSERT。
- **实测（deepseek-flash 直连，故事 5 的 10 条）**：稳定期 **TTFT 均值 1140 ms** / 总时长 2098 ms / **缓存命中 84%**；`prompt_tokens ≈ 7400`，其中 **miss 只有 ~1100**。
- **结论①**：TTFT 由 **miss 数量**决定，不由 prompt 总长决定 —— 历史从 3080 涨到 5090 字符，miss 几乎没动（987→1143），因为前面的都命中了。**"静态规则放 system、动态内容放尾部"这个设计确实吃到了前缀缓存**（`prompt.rs` 里那句注释兑现了）。
- **结论②**：**不再动「前情提要」的位置**（用户拍板）。摘要写在 system 末尾，它一变 system 字节就变、缓存局部失效 —— 但那是**每天一次**的事件；稳定期 sysC 恒 8238、命中 84%。为一天一次的抖动去搬提示词结构，是拿生成质量换几十毫秒，不划算。
- **流式过滤改「按需扣留」**（用户定）：原来固定扣最后 8 个字 = 中文流式半句话压在缓冲里，首字体感被拖；现在只在「末尾正好是某个敏感词的真前缀」时才扣那 1~4 个字，正常文字第一个字立刻下发。词表 70 条 / 最长 5 字，真前缀集合很小，成本可忽略。检测强度不降反升（精确到前缀，不是拍脑袋留 8 个）。测试 +2 条守着（首字立刻下发 / 末尾是词首时扣住）。
- **验证**：`tsc` 0 错 · 前端 312 项全过 · `cargo test --lib` 628 项 · `doclinks` 326 条 0 断链。

### 2026-11-28 配色系统与设计规范（**已发版（3.18.0）**）

- **新增 `docs/dev/DESIGN.md`**（配色与视觉规范）：视觉基调（冷灰底 222° + 暖橙 25° + 琥珀副层）、五套色源清点、色板（中性 15 级 / 暖色族 / 功能色 / 语义提醒条）、三条硬规则、对比度实测、迁移对照表。文档按【现行】/【目标】两态标注 —— 不把"打算怎么设计"混进"现在是什么"。
- **`src/theme.ts` 19 → 34 个 token**：补 `fill` / `inset` / `raise` / `lineStrong` / `accentHi` / `onAccent` / `amber` / `gold` / `info` / `infoSoft` / `teal` / `purple` / `purpleSoft` 与 6 个语义提醒条 token；新增 `GRAD_ACCENT` 常量（原来 23 处一字不差地手拼同一串渐变）。
- **收口**：裸 hex **455 → 154**、裸 rgba **155 → 138**；`SECTION_COLORS` 九色改引 `T.*`；顺带清掉 33 处「`T` 里本来就有、组件里又硬写一遍」的重复色值。剩下的 154 处是有意保留（占位渐变 / 内容色 / 提醒条变体 / 阴影），逐类写在 DESIGN §6.1。
- **插件契约**：`PluginCardTokens` 补 `fill`（运行时本来就整份 `T` 传进去，这里只是类型补全），PLUGINS.md 同步。
- **修 bug**：首页进故事时 `storyId` 拼成字符串 `"undefined"` → `(code: 14) unable to open database file`，见错误合集 **E-UI-35**。
- **新增守卫**：`tests/themeTokens.test.cjs`（禁手写主题里已有的色值）· `tests/storyIdGuard.test.cjs`（禁 `String(currentStory?.id)` / `currentStory!.id`）；两条都做过**负向实测**（注入必红、删除必绿）。
- **验证**：`tsc --noEmit` 0 错 · `npm test` **320**（node:test 310 + vitest 10）· `cargo test --lib` **652**（628 + 24 ignored）· `doclinks` **329** 条链接 0 断链。

### 2026-11-28 App 组合层重构 + dev 数据根修复（**已发版（3.18.0）**）

- **App.tsx 822 → 495 行**（守卫上限 900 → 520）：页面局部 state 下沉到 `StoryInput` / `StoryPanel` / `CharsPage` / `DirectorPanel` / `ProposalsPage`；`snapPreview` / `rollbackTo` 收进 `ProposalsPage`；`saveBranchEdit` 收进 `useStorySession`。
- **`useStorySession` 470 → 390 行**，拆出四个领域 hook：`useStoryCatalog`（故事目录）/ `useStoryEntities`（角色、关系、世界观、回顾选择）/ `useStoryProposalSession`（提案、快照、审计、事件日志）/ `useGenerationChannels`（插件与生成通道）。
- 新增 `views/AppHeader.tsx` 与 `lib/navigation.ts`；全局样式从 App 内联 `<style>` 迁入 `src/global.css`；删除死 view `relations`。
- `scripts/tauri.mjs` 固定 dev 数据根为 `src-tauri/target/debug/data`，避免 worktree / debug 启动时再生成一套空库；项目根 `data\` 仍供本地 exe，安装版仍用 `%APPDATA%\com.guchenxi.story-weaver`。
- **验证**：`tsc --noEmit` 0 错 · `npm test` **314**（node:test 304 + vitest 10）· `cargo test --lib` **652**（628 + 24 ignored）· `npm run build` ✓ · `doclinks` **325** 条链接 0 断链 · `frontend_guard` **12/12** · 启动自检 **15/0/0**（常规项）。

### 2026-11-28 错误收口 + Rust 格式门禁（**已发版（3.18.0）**）

- **前端统一错误入口**：新增 `src/lib/errors.ts`（`errorText` / `reportError` / `expectedError`）；
  `ToastProvider` 绑定全局 sink，hook 不再层层传 toast。T1 / T2 / T3 分层保持不变。
- **前端静态守卫**：`tests/errorHandling.test.cjs` 禁止无说明的静默 `catch` / `.catch(() => ...)`；
  `tests/errors.test.cjs` 覆盖错误文本归一化、T1 / silent / warn 行为。
- **后端重点写库收口**：章节关联天改成事务、创建失败清理空章、删除章事务化；
  分支删除的表错误不再静默；半截回复保存失败会写日志并追加到 SSE 事件；
  历史明文 Key 删除失败、赦免回填失败、状态/统计/摘要等后台写入失败至少写 `[scope]` 日志。
- **格式门禁**：`src-tauri` 全量 `cargo fmt`；CI rust job 增加 `cargo fmt --check`。
- **验证**：`cargo fmt --check` 0 错 · `cargo test --lib` **652**（628 + 24 ignored）·
  `npm test` **314**（node:test 304 + vitest 10）· `doclinks` 0 断链。

### 2026-12-02 ~ 12-16 手机端：局域网看剧情 / 发消息（**已发版（3.19.0）**）

- 内置 HTTP + SSE 服务（`src-tauri/src/mobile.rs`，绑 `0.0.0.0:17321`）：手机浏览器打开 `http://<电脑IP>:17321/m` → 6 位配对码（5 分钟 / 错 3 次作废）→ token 持久化（重启仍配对）。
- 独立手机页 `src-tauri/mobile-ui/`（分屏：配对 / 故事 / 天 / 剧情）；与桌面**共用** `src/lib/messageBubbles.js` / `sensitiveShared.js` 的消息泡与打码规则（E-UI-42）。
- 发消息走生成总线 `gen_bus`：手机 POST 登记 requestId → 桌面桥 `useMobileBridge`（App 层常驻）→ 桌面生成 / SSE 广播；**同一时间只允许一份生成，另一边只能「停止」**（2026-12-15 取消"手机赢"）。
- `changed` 事件（桌面删 / 改消息 → 手机重拉当天）；`hello` / `start` 带 storyId / nodeId / requestId；SSE 常驻 + 回前台补拉（E-UI-47~49）。
- 地址探测：**默认路由那块网卡优先**（电脑连手机热点时给 `172.20.10.x`；`192.168.137.1` 只在没有默认路由时兜底）；设置页每秒轮询，换网后自动刷新。
- 实机修了一批：iOS 点输入框放大（E-UI-43）、引号台词说话人显示 AI（E-UI-44）、取消生成回滚用户消息（E-UI-45）、桌面 ➤ 发送按钮（E-UI-46）、切后台不刷新 / 断网无提示（E-UI-47）、别天生成串屏（E-UI-48）、换网后还点旧地址（E-UI-50）、Vite watcher EBUSY（E-BUILD-12）。
- 验证：`cargo test --lib` 660 · `npm test` 324 + 10 · `tsc` 0 · `cargo fmt --check` 0 · `doclinks` 0 断链。遗留见 §2.3。

### 2026-12-17 外观主题：5 套配色（经典 + 暖驼纸 / 雾蓝纸 / 炭褐夜 / 墨青夜）· 未发版

- `src/theme.ts`：`THEME_OVERRIDES` / `applyTheme` / `THEMES` / `loadStoredTheme` / `saveTheme`；5 套 = 经典（冷灰，默认）+
  4 套新配色（用户 theme-preview.html 原样搬）：**暖驼纸·浅 / 雾蓝纸·浅 / 炭褐夜·深 / 墨青夜·深**。
  新增 token：`appBg`（应用根背景，可渐变）、`navBg`（侧栏底）、`inner` / `innerLine`（内心独白）；preview 的 `accent2` 映射为 `accentHi`（主按钮渐变终点）。
- **一个界面最多一个强调色**：主强调色只有 `accent`（没有 accent2 token）；语义色每套主题各自给了适配值。
- App 根背景 = `T.appBg`、内层透明；Sidebar = `T.navBg`；StoryPanel 气泡 / 旁白 / 动作 / 独白改走 token（浅色下可读）；用户气泡改 `T.accentSoft`。
- 硬编码色收口（批次 A/B）：前史框 `#14171d`→`T.inset`；PromptPoolCompare / ParamsPage / StoryInput / TimelineTree / WorldPage / ProposalsPage / CharsPage 等写死色改成 token；
  `tests/themeTokens.test.cjs` 新增「已 token 化的字面色不许回潮」守卫；theme.ts 注释 / DESIGN.md §10 把「唯一品牌橙」改成「强调色」。
- 守卫：`tests/theme.test.cjs` 重写（id 齐全、覆盖 key 必须存在、无 accent2、applyTheme 可复原、text1/2/3 对比度达标）。
- 设置弹窗「🎨 外观主题」→ localStorage `ai.theme` → `applyTheme` → reload；`main.tsx` 启动先 applyTheme。

### 2026-12-18 手机端收尾：删整天广播 / changed 去抖 / 手机跟主题 / 天列表按分支分组 · 未发版

- 删整天：`delete_timeline_node` 成功后 `notify_changed(&storyId, nodeId)`（E-UI-49 续）。
- 手机 `40-chat.js` 的 `changed` 加 120ms 去抖 → 删一组对话的 N 次广播只 reload 一次。
- 手机跟主题：`main.tsx` 启动把主题写进 `configs` 的 `ui.theme` → `/m/api/health` 返回 `theme` → 手机 `90-boot.js` 的 `PHONE_THEMES` 换 CSS 变量（12 个）；
  `app.css` 的 body 背景改 `var(--app-bg, var(--win))`（口子：以后可设 `url()` 当图片背景）。切换主题后手机需刷新页面才跟上。
- 天列表按分支分组：`/m/api/story/{id}/nodes` 顺带返回 `branches` → `30-days.js` 主线 / 各分支分组（组头：分支色点 + 名字 + 天数）。
- 验证：`cargo test --lib` 660 · `npm test` 331 + 10 · `tsc` 0 · `cargo fmt --check` 0 · `doclinks` 0 断链。

---

### 2026-12-26 外观主题收尾：GRAD_ACCENT 跟主题 / 橙 rgba / PALETTE / 模块加载 applyTheme · 未发版

- `GRAD_ACCENT` 由 `const` 字面量改为 `let`，`applyTheme` 里重算 `linear-gradient(135deg,${T.accent},${T.accentHi})` —— 之前 38 处主按钮永远是经典橙。
- 组件里 16 处写死橙 `rgba(255,122,24,…)` → `T.accent` + hex alpha / `T.accentSoft`；`TimelineTree` 的 `PALETTE` → token。
- `theme.ts` 模块求值末尾 `if (typeof localStorage !== "undefined") applyTheme(loadStoredTheme())` —— 修 `SECTION_COLORS` 等模块级常量把经典 T 抄走。
- 守卫：`tests/theme.test.cjs` 加「GRAD_ACCENT 跟着主题」；`tests/themeTokens.test.cjs` 加「不许再写死橙 rgba」。
- 验证：`npm test` 333 + 10 · `tsc` 0 · `npm run build` ✓ · doclinks 0 断链。

---

## 五、历史在哪

| 想找 | 去哪 |
|---|---|
| 某个功能当时怎么实现的、踩了什么坑 | [archive/ROADMAP-已完成.md](../archive/ROADMAP-已完成.md)（108 条，按 §10.x 编号） |
| 哪里容易炸、炸了怎么修 | [错误合集.md](错误合集.md)（**121 条** + 9 个分区标题，按症状检索；2026-11-09 实测 `^#{2,3} E-` 共 131 个标题，另有一条 `E-DEP-01` 单列） |
| 某个设计的原始方案 | [design/](../design/分支系统.md) |
| 已回退的专项实验（伏笔扫描判据/四类） | [archive/伏笔扫描-判据四类实验-2026-11-03.md](../archive/伏笔扫描-判据四类实验-2026-11-03.md) |
| 文档该信哪份 | [docs/README.md](../README.md) |

---

## 六、版本计划（2026-10-21 起的"一次只做一版"）

> 用户定的规矩：**每个版本只做一件到两件事，做完就发**，不要攒一堆半成品。
> **本节只保留了 V3.2~V3.5 的排期记录**（历史遗留）；V3.6 之后不再预先排期，
> 每版做了什么直接看上面按日期的段落，欠账看 §二。

### V3.2（已做）

| 内容 | 说明 |
|---|---|
| **角色四维属性进提示词** | `characters.stat_*` 四值此前**完全没进提示词**（模型不知道自己体力 30）。现按「档位(数字)」注入尾部【数值与状态】，并在【数据字典】解释四维含义 + 禁止血条式播报。焦点角色优先，自由模式最多 8 个 |

### V3.3（已做）

| 内容 | 说明 |
|---|---|
| **前史 / 序章** | `stories.prologue`（故事级，不随分支）。非空 → 提示词 `【前史】` 段（`【世界观】` 之前，声明"属已确立背景、非本轮剧情、冲突时以前史为准"）；空串整段不出现。新建表单可填 + 故事卡片可补写/编辑/清空 |

### V3.4（已发）

| 顺序 | 内容 | 规模 | 为什么要排在前面 |
|---|---|---|---|
| 1 | ~~**开发者工具（单窗口）**~~ ✅ **已做（2026-10-21，见上）** | 中 | 只给作者用；`import.meta.env.DEV` + `debug_assertions` 双门禁；只碰「测试」开头的故事 |
| 2 | ~~**角色卡 v2**~~ ✅ **已做（2026-10-21）** | 大 | 五个字段一次到位：`background_past` / `motivation` / `goal` / `dialogue_examples` / `behavior_rules`。贯通 6 个模块：建表+迁移、CRUD、分支复制、快照/回滚、提示词（分 system/尾部两级）、前端表单。**AI 补丁白名单故意不收录** |

### V3.5（已做）

| 内容 | 为什么推后 |
|---|---|
| ~~**世界书（lorebook）**~~ ✅ **已做（2026-10-22）** | 复用 `world_settings` 的 `category="世界书"`（不建独立子系统）：`meta_json` 存 triggers / always / priority；**触发词命中本次输入 + 最近 3 条消息**才注入，放**尾部块**（不吃前缀缓存）；总字数上限 1200、按优先级取、被挤掉会注明条数；UI 在世界观设定页的「📖 世界书」页签 |
| **开发者工具·独立窗口 + 置顶** | 要动 `capabilities`（`core:window:allow-create` / `allow-set-always-on-top`），权限增量需单独评估 |
| ~~**`stat_screen` 中文名统一**~~ DONE (2026-10-22) | `stat_screen` 的中文名统一为**「存在感」**：数据字典 / 检查补丁字段说明 / 导演监视器属性条 / 角色页表单 全用同一个词（此前监视器写「戏份」）。数据库列名保持不变 |

---

## 七、角色视角提示词 → 已归档

**已完成（2026-11-10 ~ 2026-11-14）**：消息打标 · 角色装配器 · 配对视角的历史过滤与全局兜底 ·
关键记忆按角色 · 关系提案按配对显示 · 换扮演者提示 · 双池对比预览。

设计稿与实现记录见 **[archive/角色视角提示词.md](../archive/角色视角提示词.md)**。
没做的两件（跨轮/跨天静默演进、阶段推进建议）已登记进 §2.2「明确不做」；
精简排版规则按用户决定先不动（排版是基础）。

---

## 附录：变更记录索引（v2.13 ~ v2.21.1）

> 早期变更只写在正文章节里，本表从 v2.13 起汇总。更早的细节在 archive。

| 版本 | 日期 | 内容 |
|---|---|---|
| v2.53 | 2026-10-16 | **修"发送失败留孤儿用户消息"**：`create_message` 取回 id + `delete_message` 按 id 撤销 + 失败时把文字放回输入框；顺带修正 `update_message` 被抢走 `#[tauri::command]` 属性 |
| v2.52 | 2026-10-16 | 生成链路验收反馈：提示位置修复（输入框旁补"正在生成中"）；**超时本次未验证到**（报错是连接阶段立即失败，非"连上不回应"）|
| v2.51 | 2026-10-16 | **主生成链路加超时与取消**：连接/首字节 90s、流式空闲 60s、`cancel_generation` + 停止按钮；失败保留已生成部分并标记；补发事件修监听器泄漏 |
| v2.50 | 2026-10-16 | 树状图管理平行故事完成：`branches.note` 列 + `rename_branch`（只改标签）+ ✏ 弹窗 |
| v2.49 | 2026-10-16 | **分支系统完成**（7 步全部走完）；适用范围标记：主要面向"主线 + 第一层分支" |
| v2.48 | 2026-10-16 | **修"分支里看不到共享历史"**：过滤层 / 渲染层 / 路径层三处叠加，新增 `branchPathIds` 区分"本分支·共享历史·别的分支" |
| v2.47 | 2026-10-16 | 时间维两处修复：支线行不再污染"时间流逝"游标；`+下一天` 改为按"上一个节点"推导分支 |
| v2.46 | 2026-10-16 | 分支第 6 步：时间维树形化 + 树状图视觉增强 + 删除分支（只删自己的 / 被依赖则拒绝 / 当前分支被删则归主线）|
| v2.45 | 2026-10-16 | **修"分支节点显示成主线"**：`list_timeline_nodes` 的 SQL 漏查 `branch_id` → 前端全回退主线；补 SQL + 5 处构造点 + 测试守着 |
| v2.44 | 2026-10-16 | 分支隐式状态彻底去掉：`list_timeline_nodes` 接 `branchId`，以界面为准并把 `current_branch_id` 校正 |
| v2.43 | 2026-10-16 | **白屏真凶 = TDZ**：派生值在组件体顶层求值，`currentBranchId` 声明在后 → `Cannot access before initialization` |
| v2.42 | 2026-10-16 | 修白屏：`current_branch_id` 悬空 → `resolve_branch` 两层校验并自愈；新增全局错误边界 |
| v2.41 | 2026-10-16 | 时间维/列表改为"只显示当前分支这一条线"（共享历史 + 本分支）；树状图仍显示全部 |
| v2.40 | 2026-10-16 | 修前端折叠 bug：`treeExpanded` 永远空 → 有分叉后只剩第一个节点；改为"默认全展开、只记被收起的" |
| v2.39 | 2026-10-16 | 修分支连加天重复天数（`ancestor_ids` 漏了起点自身）；新增时间线树状图调试视图 |
| v2.38 | 2026-10-16 | 修"分叉点被删"半坏数据：删除被依赖节点改为拒绝；悬空时天数兜底接着主线 |
| v2.37 | 2026-10-16 | 用户实测修复：切分支后默认节点跑到别的分支；其它分支节点改只读；天数基准改为"本分支 ∪ 父链" |
| v2.36 | 2026-10-16 | 分支第 5 步：顶部分支切换条 + 新建分支弹窗（名称/分叉节点/复制行数预览）|
| v2.35 | 2026-10-16 | 分支第 4 步：`set_current_branch` / `get_current_branch`；characters/relations/world 共 13 个函数改为解析当前分支 |
| v2.34 | 2026-10-16 | 分支第 3 步（3-5）：系统提示词三大块与尾部数值段按分支读；检查/演进按分支 |
| v2.33 | 2026-10-16 | 分支第 3 步（3-4）：建节点与消息写入带分支归属；`list_timeline_nodes` 保持全树并加测试守着 |
| v2.32 | 2026-10-16 | 分支第 3 步（3-3）：阶段摘要与设定版本分支感知；回滚改为只清当前分支的行 |
| v2.31 | 2026-10-16 | 分支第 3 步（3-2）：关系与世界观分支感知；修"分支的关系指向主线角色行" |
| v2.30 | 2026-10-16 | 分支第 3 步（3-1）：`resolve_branch` / `set_current_branch`；角色表全面分支感知；端到端测试证明三分支互不干扰 |
| v2.29 | 2026-10-16 | 分支第 2 步（CRUD）：`branch.rs` + 三个命令；修"匿名 `?` 被当成 `?1` 导致嵌套复制静默丢数据" |
| v2.28 | 2026-10-16 | 分支第 1 步（数据层）：`branches` 表 + 10 张表加 `branch_id` + 9 个索引；5 项迁移测试 + 真机库实跑 |
| v2.27 | 2026-10-14 | 分支口径按用户设计文档重写：`branches` 表（UUID/名称/颜色）、不限嵌套、删除暂不做 |
| v2.26 | 2026-10-12 | 版本升 V2.1 + 写入分支实施方案；README 明确"分支是手动的" |
| v2.25 | 2026-10-12 | 直接编辑设定也有退路：编辑前自动存临时版本（10 处写入点、会话内只存一次）|
| v2.24 | 2026-10-12 | 回滚安全垫：回滚前存会话内临时版本（退出即失效）+ ⏳ 徽标 + 清理按钮 |
| v2.23 | 2026-10-12 | 命名歧义修正：「设定快照」→「设定版本」、「请求快照」→「请求记录」，共 28 处 |
| v2.22 | 2026-10-12 | 回滚差异预览 + 真机测出并修掉两个"假差异"bug |
| v2.21.1 | 2026-10-12 | 修正时间线树控件触发条件：由"有子节点"改为"**这棵树有分叉**"——线性故事里每个节点都有一个子节点，原实现导致满屏 ▸ 与缩进；无分叉时一律不显示 |
| v2.21 | 2026-10-12 | 时间线树完成：`parent_id` 迁移 + 5 个树纯函数 + 8 项单测；跨天装配改按父链 |
| v2.20 | 2026-10-12 | 立第五批主体：时间线树 → 快照增强 → 分支 → 插件 → 结构化管理 → RAG；打包暂缓到 V3.0 |
| v2.19 | 2026-10-12 | 合规增补十项（不绕过第三方过滤 / 不获取利益 / 未成年人保护 / 导出加 AI 声明 …）|
| v2.18 | 2026-10-12 | 首次启动强制确认弹窗定稿；烧录标识改为固定行为、界面无开关 |
| v2.17 | 2026-10-12 | 对外发布合规强化：LICENSE 加免责附录；README 加定位；首启弹合规章 |
| v2.16 | 2026-10-11 | 生成结果写入「AI」标识（可见角标 + PNG tEXt），重编码保留服务商文本块 |
| v2.15 | 2026-10-11 | 立绘 P4 收尾：`characterToPrompt` 一键预填；重出带原提示词与种子 |
| v2.14 | 2026-10-11 | 来源标识与合规导出：AI 角标 + 按来源筛选；导出文件名带 `_AI` |
| v2.13 | 2026-10-11 | 合规加固：撤回"关水印"建议；新增单测锁住字节直通、不剥离元数据 |
