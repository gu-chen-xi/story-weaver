// Tauri 命令的参数名是**前端传过来的键名**（camelCase），Rust 的 snake_case 规范在这里不适用。
// 这一条 crate 级 allow 一次性消掉 ~139 条 `should have a snake case name` 警告（2026-10-18）。
#![allow(non_snake_case)]

mod api;
mod branch;
mod chapters;
mod characters;
mod check;
mod command_registry;
mod data_admin;
mod db;
mod db_guard;
mod dev;
mod director;
mod evolution;
mod export;
mod foreshadow;
#[cfg(test)]
mod frontend_guard;
mod gen_bus;

/// 全局 `AppHandle`（`feat/ios-remote`，2026-12-02）。
///
/// 为什么需要：手机发消息时**不由服务端自己生成**，而是交给桌面 WebView 去调
/// 现有生成命令 —— 那样 15 个参数（扮演谁、篇幅、约束…）全都现成，不会传错。
/// 服务端只是"把话递过去"，所以要有一条通道能拿到 app handle 去 emit 事件。
///
/// 注意：`static` 必须写在**模块作用域**。原先 `app_handle()` 与 `set_app_handle()`
/// 各自在函数体内声明了一个同名 `static A` —— 那是**两个不同的 OnceLock**：
/// 写的往里塞，读的永远是空，手机发消息恒返回 503「电脑上的软件没在运行」。
static APP_HANDLE: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

pub fn app_handle() -> Option<&'static tauri::AppHandle> {
    APP_HANDLE.get()
}

fn set_app_handle(app: &tauri::AppHandle) {
    let _ = APP_HANDLE.set(app.clone());
}
mod gen_cancel;
mod generate_stream;
mod generator;
mod generator_cloud;
// 2026-11-30：HTTP 客户端守卫 —— 只做测试，所以 cfg(test)
mod generator_ingest;
#[cfg(test)]
mod http_guard;
mod image_stamp;
mod keychain;
mod keys;
mod memory;
mod mobile;
mod ollama;
mod outline;
mod pardon;
mod paths;
mod perform;
mod portrait_protocol;
mod portraits;
mod promise;
mod recall;
mod relation_ledger;
mod relations;
pub mod reply_eval;
mod security_guards;
mod snapshots;
mod stat_change;
mod state_extract;
mod story_db;
mod timeline;
mod tokens;
mod world;

use sqlx::SqlitePool;
use std::str::FromStr;
use tauri::Emitter;
use tauri::Manager;

/// 第四批 ⑥ P1：把生成结果入库（**唯一同时知道生成与素材库的地方**，内部走 portrait_import）
#[tauri::command]
async fn generator_ingest(
    req: generator_ingest::IngestRequest,
) -> Result<portraits::PortraitItem, String> {
    generator_ingest::ingest(&req).await
}

/// 读云端配置（配置表里的键；API Key 以系统凭据库为准，configs 里只作遗留兜底）
async fn read_cloud_config(pool: &SqlitePool) -> generator_cloud::CloudConfig {
    let mut cache: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for k in [
        "portrait.cloud_url",
        "portrait.cloud_model",
        "portrait.cloud_api_key",
        "portrait.cloud_request_url",
        "portrait.cloud_body_template",
        "portrait.cloud_response_path",
        "portrait.cloud_auth_style",
        "portrait.cloud_extra_headers",
        "portrait.cloud_ok_status",
        "portrait.cloud_response_raw_b64",
    ] {
        let v = match db::get_config(pool, k).await {
            Ok(Some(v)) => v,
            Ok(None) => String::new(),
            Err(e) => {
                eprintln!("[config] 读取云端配置 {k} 失败，按空值处理：{e}");
                String::new()
            }
        };
        cache.insert(k.to_string(), v);
    }
    // **凭据库优先**（Key 的正确位置）。表里那份只在"凭据库还没有"时当遗留兜底 ——
    // 反向优先会让历史明文永远压过用户后来设的新 Key（旧实现就是这个毛病）。
    match keys::get(keys::PORTRAIT_ACCOUNT) {
        Some(k) => {
            cache.insert("portrait.cloud_api_key".to_string(), k);
        }
        None => { /* 保持表里的值（若有），并等启动清理把它搬走 */ }
    }
    generator_cloud::CloudConfig::from_map(&|k: &str| cache.get(k).cloned().unwrap_or_default())
}

/// 用界面当前值覆盖已保存配置（留空的字段保留原值；Key 留空时若用户填了就用界面值）
fn merge_cloud(
    mut saved: generator_cloud::CloudConfig,
    ov: &generator_cloud::CloudOverrides,
) -> generator_cloud::CloudConfig {
    saved.apply_overrides(ov);
    saved
}

/// 第四批 ⑥ P3：保存云端通道配置（前端"保存云端配置"按钮）
#[tauri::command]
async fn generator_save_cloud_config(
    pool: tauri::State<'_, SqlitePool>,
    config: generator_cloud::CloudOverrides,
    apiKey: Option<String>,
) -> Result<String, String> {
    let lib_pool = pool.inner().clone();
    let mut saved = 0;
    let pairs: [(&str, Option<String>); 9] = [
        ("portrait.cloud_url", config.base_url),
        ("portrait.cloud_model", config.model),
        ("portrait.cloud_request_url", config.url),
        ("portrait.cloud_body_template", config.body_template),
        ("portrait.cloud_response_path", config.response_path),
        // 两条通道的取图路径分开存（形状不同，共用一个键会串）
        (
            "portrait.cloud_openai_response_path",
            config.openai_response_path,
        ),
        ("portrait.cloud_auth_style", config.auth_style),
        ("portrait.cloud_extra_headers", config.extra_headers),
        // 2026-11-08：跨源图床白名单（命中才带鉴权头）
        ("portrait.cloud_download_hosts", config.download_hosts),
        // ⚠ **不要把 Key 写进配置表** —— 那等于明文落盘（见 keys.rs 顶部注释）。
        // Key 一律走系统凭据库（下面的 keychain/keys::set）。
    ];
    for (k, v) in pairs {
        if let Some(val) = v {
            db::set_config(&lib_pool, k, &val)
                .await
                .map_err(|e| e.to_string())?;
            saved += 1;
        }
    }
    // Key **只**进系统凭据库（配置表里绝不留明文）
    let key_to_store = apiKey.unwrap_or_default();
    let mut key_note = String::new();
    if !key_to_store.trim().is_empty() {
        match keys::set(keys::PORTRAIT_ACCOUNT, &key_to_store) {
            Ok(()) => key_note = "；API Key 已存入系统凭据库".to_string(),
            Err(e) => return Err(format!("配置已保存，但 API Key 写入系统凭据库失败：{e}")),
        }
    }
    Ok(format!("已保存 {saved} 项云端配置{key_note}"))
}

/// 主模型 Key 是否已设置（**绝不回传明文**，只回布尔值）。
///
/// 用途：界面上给用户一个"已保存"的确认 ——
/// Key 存在系统凭据库里，界面无法自己判断，以前只能让用户"留空试试"。
#[tauri::command]
fn main_model_key_status() -> serde_json::Value {
    serde_json::json!({
        "has_key": keys::get(keys::MAIN_MODEL_ACCOUNT).is_some(),
    })
}

/// 清除绘图云端通道的 API Key（2026-10-25）。
///
/// 为什么要有：这个 Key 存在系统凭据库里，界面只能看到"已存在 / 未设置"，
/// 看不到也验不了里面的值。用户如果**不认识**这条凭据（比如是很早以前填的短 Key），
/// 没有清除入口就只能一直将就 —— 而且凭据管理器里的条目连名字都不好认。
/// 只删凭据库那一条：不动对话模型的 Key、不动已保存的地址/模板、不动素材库。
#[tauri::command]
fn generator_clear_cloud_key() -> Result<String, String> {
    keys::set(keys::PORTRAIT_ACCOUNT, "")?;
    Ok("已清除绘图通道的 API Key（对话模型的 Key 不受影响）".to_string())
}

/// 第四批 ⑥ P3：读取云端通道配置给界面（Key 不回传明文，只回传"是否已设置"）
#[tauri::command]
async fn generator_get_cloud_config(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<serde_json::Value, String> {
    let lib_pool = pool.inner().clone();
    let cfg = read_cloud_config(&lib_pool).await;
    Ok(serde_json::json!({
        "base_url": cfg.base_url,
        "model": cfg.model,
        "url": cfg.url,
        "body_template": cfg.body_template,
        "response_path": cfg.response_path,
        "openai_response_path": cfg.openai_response_path,
        "auth_style": cfg.auth_style,
        "extra_headers": cfg.extra_headers,
        "download_hosts": cfg.download_hosts,
        "has_api_key": !cfg.api_key.trim().is_empty(),
    }))
}

/// 第四批 ⑥ 附加项：给生成结果烧录「AI 生成」显式角标 + 隐式元数据标识（**加**标识，不是去标识）
/// 入参为临时文件路径；返回新文件路径（原文件不动）。失败时返回原因，调用方应**降级为按原图入库**。
#[tauri::command]
fn stamp_ai_label(path: String) -> Result<String, String> {
    let src = std::path::Path::new(&path);
    if !src.exists() {
        return Err(format!("文件不存在：{path}"));
    }
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    if !image_stamp::is_png(&bytes) {
        return Err("目前只支持对 PNG 烧录角标（其它格式请保持原样，或用文件名 _AI 标识）".into());
    }
    let stamped = image_stamp::stamp_ai_label(&bytes)?;
    let dir = generator::temp_dir();
    image_stamp::write_stamped(&dir, &stamped, 0)
}

/// 第四批 ⑥ P1：列出立绘生成通道（如实报告每个通道是否已实装）
#[tauri::command]
fn generator_list() -> Vec<generator::GeneratorDescriptor> {
    generator::registry()
}

/// 第四批 ⑥ P1：通道连接测试（只读探测，不产图）
#[tauri::command]
async fn generator_probe(
    pool: tauri::State<'_, SqlitePool>,
    generatorId: String,
    baseUrl: Option<String>,
    config: Option<generator_cloud::CloudOverrides>,
) -> Result<generator::GenProbe, String> {
    let lib_pool = pool.inner().clone();
    let saved = read_cloud_config(&lib_pool).await;
    let mut ov = config.unwrap_or_default();
    // 地址优先取"界面上填的"，没填则取已保存的
    if ov.base_url.as_deref().unwrap_or("").trim().is_empty() {
        ov.base_url = Some(baseUrl.unwrap_or_default());
    }
    let merged = merge_cloud(saved, &ov);
    let base = merged.base_url.clone();
    generator::probe(&generatorId, &base, &merged).await
}

/// 第四批 ⑥ P1：生成立绘 → 结果落临时目录（入库由前端调 portrait_import 完成，严守 R1）
#[tauri::command]
async fn generator_generate(
    pool: tauri::State<'_, SqlitePool>,
    generatorId: String,
    req: generator::GenRequest,
    config: Option<generator_cloud::CloudOverrides>,
) -> Result<generator::GenResult, String> {
    let lib_pool = pool.inner().clone();
    // 本地通道用 portrait.base_url；云端通道用云端配置（也会带上界面/已保存的覆盖值）
    let saved = read_cloud_config(&lib_pool).await;
    let merged = merge_cloud(saved, &config.unwrap_or_default());
    let local_url = db::get_config(&lib_pool, "portrait.base_url")
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let base_url = if merged.base_url.trim().is_empty() {
        local_url
    } else {
        merged.base_url.clone()
    };
    let api_key = if merged.api_key.trim().is_empty() {
        crate::keychain::get_api_key("portrait_api_key".to_string())
            .unwrap_or(None)
            .unwrap_or_default()
    } else {
        merged.api_key.clone()
    };
    generator::generate(&generatorId, &base_url, &api_key, &merged, &req).await
}
/// 列出 temp/ 里的中间文件（「临时文件」页用）
#[tauri::command]
fn generator_list_temp() -> Vec<generator::TempFileInfo> {
    generator::list_temp()
}

/// 第四批 ⑥ P1：清理生成临时目录（保留 keep 里的文件）
#[tauri::command]
fn generator_cleanup_temp(keep: Vec<String>) -> usize {
    generator::cleanup_temp(&keep)
}

#[tauri::command]
async fn get_config(
    pool: tauri::State<'_, SqlitePool>,
    key: String,
) -> Result<Option<String>, String> {
    let pool = pool.inner().clone();
    db::get_config(&pool, &key).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_config(
    pool: tauri::State<'_, SqlitePool>,
    key: String,
    value: String,
) -> Result<(), String> {
    let pool = pool.inner().clone();
    db::set_config(&pool, &key, &value)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_stories(pool: tauri::State<'_, SqlitePool>) -> Result<Vec<db::StorySummary>, String> {
    let pool = pool.inner().clone();
    db::list_stories(&pool).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_story(
    pool: tauri::State<'_, SqlitePool>,
    title: String,
    time_origin: String,
    // v3.3：前史/序章（可选）。前端不传时 serde 会给 None → 按空串处理，
    // 这样老前端调用不会因为多一个参数而报错。
    prologue: Option<String>,
) -> Result<db::StorySummary, String> {
    let pool = pool.inner().clone();
    let prologue = prologue.unwrap_or_default();
    let id = db::create_story(&pool, &title, &time_origin, &prologue)
        .await
        .map_err(|e| e.to_string())?;
    // 同时建该故事的 story.db
    story_db::init_story_db(&id.to_string())
        .await
        .map_err(|e| e.to_string())?;
    let list = db::list_stories(&pool).await.map_err(|e| e.to_string())?;
    list.into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "创建后未找到".to_string())
}

/// v3.3：改"前史/序章"。空串 = 清空（提示词里整段消失）。
#[tauri::command]
async fn update_story_prologue(
    pool: tauri::State<'_, SqlitePool>,
    id: i64,
    prologue: String,
) -> Result<(), String> {
    let pool = pool.inner().clone();
    db::update_story_prologue(&pool, id, &prologue)
        .await
        .map_err(|e| e.to_string())
}

/// 原生二次确认（2026-11-07，安全审计 F-05）。
///
/// 为什么是**系统对话框**而不是网页里的确认：网页里的一切注入脚本都能伪造
/// （它自己调一遍 confirm 就行）；系统对话框是 Rust 侧弹的，攻击者拿不到。
///
/// 只用在这四个**丢了就真没了**的命令上（用户 2026-11-07 定的 C 方案）：
/// delete_story / rollback_snapshot / purge_temporary_snapshots / delete_branch。
/// 其它写操作有版本快照兜底，不值得每次烦人。
fn confirm_destructive(app: &tauri::AppHandle, what: &str, detail: &str) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    app.dialog()
        .message(format!("{detail}\n\n这是不可逆操作。"))
        .title(format!("确认{what}？"))
        .kind(MessageDialogKind::Warning)
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
        .blocking_show()
}

#[tauri::command]
async fn delete_story(
    app: tauri::AppHandle,
    pool: tauri::State<'_, SqlitePool>,
    id: i64,
) -> Result<(), String> {
    if !confirm_destructive(
        &app,
        "删除故事",
        &format!("将删除故事 #{id} 的全部数据（剧情、角色、立绘引用、设定版本）。"),
    ) {
        return Err("已取消（原生确认未通过）".into());
    }
    let pool = pool.inner().clone();
    // 删 story.db 文件及其目录
    let path = story_db::story_db_path(&id.to_string());
    let _ = std::fs::remove_file(&path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::remove_dir(parent);
    }
    db::delete_story(&pool, id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_characters(storyId: String) -> Result<Vec<characters::Character>, String> {
    characters::list_characters(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_character(
    storyId: String,
    input: characters::CharacterInput,
) -> Result<i64, String> {
    characters::create_character(&storyId, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_character(
    storyId: String,
    id: i64,
    input: characters::CharacterInput,
) -> Result<(), String> {
    characters::update_character(&storyId, id, &input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn character_usage(storyId: String) -> Result<Vec<characters::CharacterUsage>, String> {
    characters::character_usage(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_character(storyId: String, id: i64) -> Result<(), String> {
    characters::delete_character(&storyId, id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_world_settings(storyId: String) -> Result<Vec<world::WorldSetting>, String> {
    world::list_world_settings(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_world_setting(
    storyId: String,
    key: String,
    value: String,
    isHardRule: bool,
    category: String,
    metaJson: String,
) -> Result<i64, String> {
    world::create_world_setting(&storyId, &key, &value, isHardRule, &category, &metaJson)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_world_setting(
    storyId: String,
    id: i64,
    key: String,
    value: String,
    isHardRule: bool,
    category: String,
    metaJson: String,
) -> Result<(), String> {
    world::update_world_setting(&storyId, id, &key, &value, isHardRule, &category, &metaJson)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn detect_world_conflicts(storyId: String) -> Result<Vec<world::WorldConflict>, String> {
    world::detect_world_conflicts(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_world_setting(storyId: String, id: i64) -> Result<(), String> {
    world::delete_world_setting(&storyId, id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_relations(storyId: String) -> Result<Vec<relations::Relation>, String> {
    relations::list_relations(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn create_relation(
    storyId: String,
    fromId: i64,
    toId: i64,
    relationType: String,
    direction: String,
    strength: i64,
    state: String,
    description: String,
    evidence: String,
) -> Result<i64, String> {
    relations::create_relation(
        &storyId,
        fromId,
        toId,
        &relationType,
        &direction,
        strength,
        &state,
        &description,
        &evidence,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn update_relation(
    storyId: String,
    id: i64,
    relationType: String,
    direction: String,
    strength: i64,
    state: String,
    description: String,
    evidence: String,
) -> Result<(), String> {
    relations::update_relation(
        &storyId,
        id,
        &relationType,
        &direction,
        strength,
        &state,
        &description,
        &evidence,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_relation(storyId: String, id: i64) -> Result<(), String> {
    relations::delete_relation(&storyId, id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_api_connection(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<api::TestResult, String> {
    let pool = pool.inner().clone();
    api::test_connection(&pool).await
}

#[tauri::command]
async fn ensure_first_node(storyId: String) -> Result<timeline::TimelineNode, String> {
    timeline::ensure_first_node(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_messages(storyId: String, nodeId: i64) -> Result<Vec<timeline::Message>, String> {
    timeline::list_messages(&storyId, nodeId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_message(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    nodeId: i64,
    role: String,
    content: String,
    mode: String,
    // 时段标记（2026-10-29）：早 / 午 / 晚；只在用户消息上打，存 meta、不写正文
    tod: Option<String>,
    // 2026-11-10：这一轮的扮演者 —— 写进 meta.ai_role / meta.my_role，
    // 给「角色视角」提示词装配器取料（空 / 「自由」= 不记）
    aiRole: Option<String>,
    myRole: Option<String>,
) -> Result<i64, String> {
    let id = timeline::create_message(
        &storyId,
        nodeId,
        &role,
        &content,
        &mode,
        tod.as_deref(),
        aiRole.as_deref().unwrap_or(""),
        myRole.as_deref().unwrap_or(""),
    )
    .await
    .map_err(|e| e.to_string())?;
    // 2026-11-19：写消息 = 最近编辑（首页「最近编辑」排序靠它；见 db::touch_story 的注释）
    if let Err(e) = db::touch_story(pool.inner(), &storyId).await {
        eprintln!("[lib] 更新故事最近编辑时间失败：{e}");
    }
    Ok(id)
}

#[tauri::command]
async fn list_timeline_nodes(
    storyId: String,
    branchId: Option<String>,
) -> Result<Vec<timeline::TimelineNode>, String> {
    // 第五批 ③：**以界面传来的分支为准**，顺手把记录校正过来。
    // 为什么：`stories.current_branch_id` 是隐式状态，一旦与界面不同步，
    // 就会出现"界面在主线、节点却建到分支"这类看不见的错（实测踩到）。
    // 界面每次加载时间线都会调这个命令 → 这里是最自然的"校正点"。
    if let Err(e) = branch::set_current_branch(&storyId, &branchId).await {
        eprintln!("[branch] 校正当前分支失败（忽略）：{e}");
    }
    // 注意：**仍返回全树** —— 树状图与父子关系判断需要看到所有分支的节点；
    // "只显示当前分支这一条线"是界面侧的过滤（filter by branch_id）。
    timeline::list_timeline_nodes(&storyId)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_next_day_node(
    storyId: String,
    branchId: Option<String>,
    afterNodeId: Option<i64>,
) -> Result<timeline::TimelineNode, String> {
    // 分支怎么定：**节点确实属于某条分支**时按节点推导，否则信界面传来的 branchId。
    //
    // 为什么不能无条件按节点推导（用户实测的 bug）：
    //   新建一条分支时，它的"最后一个节点"就是**分叉点本身** —— 而分叉点属于共享历史
    //   （`branch_id IS NULL`）。`branch_of_node_in_story` 对共享历史返回 `Some(None)`，
    //   即"在主线"，于是「下一天」被建到了**主线**里（数字：建了分支、点下一天，主线多一天）。
    //
    //   共享历史在**每条线**上都成立，它无法区分"主线"和"某条还没写过内容的分支"，
    //   所以只认 `Some(Some(b))`（节点挂在真分支上）；其余情况一律用 branchId。
    let derived = match afterNodeId {
        Some(nid) => timeline::branch_of_node_in_story(&storyId, nid).await,
        None => None,
    };
    let resolved = timeline::resolve_branch_for_new_node(derived, branchId);
    timeline::create_next_day_node_with(&storyId, resolved)
        .await
        .map_err(|e| e.to_string())
}

/// 章节（2026-10-30）：章 ↔ 天 多对多，只读聚合。
#[tauri::command]
async fn list_chapters(storyId: String) -> Result<Vec<chapters::Chapter>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    chapters::list_in(&pool, &branch)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_chapter(storyId: String, title: String, nodeIds: Vec<i64>) -> Result<i64, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    chapters::create_in(&pool, &branch, &title, &nodeIds)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_chapter_nodes(
    storyId: String,
    chapterId: i64,
    nodeIds: Vec<i64>,
) -> Result<(), String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    chapters::set_nodes_in(&pool, chapterId, &nodeIds)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_chapter(
    storyId: String,
    chapterId: i64,
    title: Option<String>,
    status: Option<String>,
    synopsis: Option<String>,
    goal: Option<String>,
    targetWords: Option<i64>,
    act: Option<i64>,
    orderNo: Option<i64>,
) -> Result<bool, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    chapters::update_in(
        &pool,
        chapterId,
        title.as_deref(),
        status.as_deref(),
        synopsis.as_deref(),
        goal.as_deref(),
        targetWords,
        act,
        orderNo,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_chapter(storyId: String, chapterId: i64) -> Result<bool, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    chapters::delete_in(&pool, chapterId)
        .await
        .map_err(|e| e.to_string())
}

/// 还没归章的天（有正文的 day 节点）
#[tauri::command]
async fn list_unassigned_days(storyId: String) -> Result<Vec<(i64, String)>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    chapters::unassigned_days(&pool, &branch)
        .await
        .map_err(|e| e.to_string())
}

/// 规则扫描伏笔候选（零成本）：只扫已归章的天摘要，写入 proposed
#[tauri::command]
async fn scan_foreshadow_proposals(storyId: String, chapterId: Option<i64>) -> Result<i64, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    foreshadow::scan_proposals_in(&pool, &branch, chapterId)
        .await
        .map_err(|e| e.to_string())
}

/// 按章导出全书（2026-10-30 阶段④）：章标题当标题、天不再出现；未归章的天收在末尾
#[tauri::command]
async fn export_chapters(storyId: String, format: Option<String>) -> Result<String, String> {
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    export::export_by_chapters(&storyId, &format.unwrap_or_else(|| "md".into()), &branch).await
}

/// Ollama 配置读取（插件卡用）
#[tauri::command]
async fn ollama_get(pool: tauri::State<'_, SqlitePool>) -> Result<ollama::Cfg, String> {
    Ok(ollama::load(pool.inner()).await)
}

/// Ollama 配置写入：只收已知字段，地址/上下文做归一化
#[tauri::command]
async fn ollama_set(
    pool: tauri::State<'_, SqlitePool>,
    enabled: Option<bool>,
    baseUrl: Option<String>,
    model: Option<String>,
    contextWindow: Option<i64>,
    foreshadowScan: Option<bool>,
) -> Result<(), String> {
    let p = pool.inner();
    if let Some(v) = enabled {
        crate::db::set_config(p, ollama::KEY_ENABLED, if v { "true" } else { "false" })
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(v) = baseUrl {
        let n = ollama::normalize_base_url(&v)?;
        crate::db::set_config(p, ollama::KEY_BASE_URL, &n)
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(v) = model {
        crate::db::set_config(p, ollama::KEY_MODEL, v.trim())
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(v) = contextWindow {
        crate::db::set_config(p, ollama::KEY_CTX, &ollama::normalize_ctx(v).to_string())
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(v) = foreshadowScan {
        crate::db::set_config(p, ollama::KEY_FORESHADOW, if v { "true" } else { "false" })
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 「测试对话」：只用插件里的地址 + 模型发一句，验证本地服务（与云端隔离）
#[tauri::command]
async fn ollama_test_chat(pool: tauri::State<'_, SqlitePool>) -> Result<String, String> {
    let cfg = ollama::load(pool.inner()).await;
    ollama::test_chat(&cfg).await
}
/// 检查地址是否有 Ollama 在跑（不启动、不下载）
#[tauri::command]
async fn ollama_probe(baseUrl: Option<String>) -> Result<String, String> {
    let base = baseUrl.unwrap_or_else(|| ollama::DEFAULT_BASE_URL.to_string());
    ollama::probe(&base).await
}

/// 本地扫描伏笔（2026-10-31）：按章分批（每批 2 章）交给 Ollama；
/// 每次输入 = 全部日摘要 + 本批两章的原文；严格行协议；结果进同一个「提议」列表（source=local）。
#[derive(serde::Serialize)]
pub struct LocalScanReport {
    pub rounds: i64,
    pub chapters: i64,
    pub added: i64,
    pub capped: bool,
    pub note: String,
}

/// 去符号后的“核”（用于模糊去重：同一件事换个标点/天数前缀不算新）
fn scan_core(s: &str) -> String {
    s.chars()
        .filter(|c| !"；;。，,、！!？?：: \u{3000} \"'\u{201c}\u{201d}*\u{2026}".contains(*c))
        .collect()
}

/// 跨批候选累积（2026-11-08 修 ROADMAP #18）。
///
/// 背景：这里原来声明了 `found_now` 却**从没写入**，于是 `prev_found` 恒空 ——
/// 「已发现的候选带进后续批次」这条设计等于不存在（去重靠库里 existing 兜着，所以没出事）。
/// 现在把本轮**真正处理过的候选**并进「最近 cap 条」，并抽成纯函数以便单测。
fn accumulate_prev_found(prev: &mut Vec<String>, seen: &[String], cap: usize) {
    for x in seen {
        if !prev.iter().any(|y| y == x) {
            prev.push(x.clone());
        }
    }
    if prev.len() > cap {
        let cut = prev.len() - cap;
        prev.drain(0..cut);
    }
}

/// 轮数 = **章数**（2026-11-03 起一批只喂一章）。
///
/// 为什么从 ⌈章数/2⌉ 改成章数：一批两章时模型要自己判断"这条伏笔属于第几章"，
/// 实测会把「第 11 天」写成「第 11 章」。改成一批一章后，**章号由后端绑定**，
/// 模型连章号都不用写，这类错误从根上没了。
pub fn local_scan_rounds(chapters: i64) -> i64 {
    chapters.max(0)
}

fn local_scan_system_prompt() -> String {
    // 2026-11-04：**本地模型走单步**（双规制）。
    // 实测（qwen3.5:9b / qwen2.5:7b，两个故事、多种措辞）：两步式里的「是/否」
    // 它们永远判「否」—— 一章之内绝大多数细节本来就不会再出现，能判出「是」
    // 需要理解"同一场戏内的了结"，这个量级的模型做不到。但它**找东西**是准的，
    // 所以本地只保留列举，不判定；两步式留给云端模型（见文档 §一之补 10）。
    let mut s = String::new();
    s.push_str("你是长篇小说的伏笔审校。给你【前情摘要】和【本批章节原文】。\n");
    s.push_str("任务：找出这一章里「被提起、却没交代清楚」的东西或话题，列 6~10 条。\n");
    s.push_str(
        "判断标准：它在这段里出现过，但**没有说清**（没说哪来的、没兑现、没解释、被咽回去了）。\n",
    );
    s.push_str("**什么叫心声/台词**（这两种是原文，不是伏笔）：\n");
    s.push_str(
        "· 心声 = 角色心里想的，常被括号或星号包起来，如「（他是不是生气了）」「*她又来了*」；\n",
    );
    s.push_str("· 台词 = 角色说出口的话，常带引号，或前面有「他说」「她说」「我问」。\n");
    s.push_str(
        "伏笔不是这些句子，而是句子里**没交代清楚的那个东西**，要用你自己的话概括成名词性短语。\n",
    );
    s.push_str("**写法（很重要，照这个来）**：\n");
    s.push_str("  坏写法：夏婉琴说以后别来了的狠话（写了人、写了动作）\n");
    s.push_str("  好写法：「以后别来了」的狠话 / 门闩上的手 / 抽屉里的两把钥匙 / 走慢三分钟的表\n");
    s.push_str("每行一条，严格格式：〔伏笔〕<东西或话题>\n");
    // 2026-11-04 用户要求：输出里不许出现「用户」「AI」这两个词（会写出「用户声称…」这种）
    s.push_str("只写东西或话题本身：不要写谁做了什么，不要出现人名，**也不许出现「用户」「AI」这两个词**，\n");
    s.push_str("不要出现「我/你/他/她」，不要照抄台词，20 字以内。\n");
    s.push_str("不要为了凑数硬找；实在找不到，只输出一行「无」，下一行用一句话说明为什么。");
    s
}

/// 云端扫描的提示词（2026-11-07，双规制里的「云端两步」）。
///
/// 和本地单步的区别：云端模型能判「这一条当场有没有被消化」，所以让它先用一张表
/// 把细节和判断写在一起（一条一行：`细节 → 是/否`），再把「否」的改写成伏笔。
/// 本地小模型做不了这个判断（实测「是」出现率 0/4），所以本地只用单步。
fn cloud_scan_system_prompt() -> String {
    let mut s = String::new();
    s.push_str("你是长篇小说的伏笔审校。给你【前情摘要】和【本批章节原文】。\n");
    s.push_str("任务：找出「当时没说清、后面应当回收」的东西或话题。\n");
    s.push_str(
        "判据：这条**当场有没有被消化** —— 被解释过、被接住过、当场用掉了 = 是；还悬着 = 否。\n",
    );
    s.push_str("【输出格式：两步，不许跳过第一步】\n");
    s.push_str("第一步（必做）：一条一行，先写**具体细节**，再用「→ 是」或「→ 否」标出判断。\n");
    s.push_str("  例：1. 夏婉琴没抬眼 → 否\n");
    s.push_str("      2. 她路过时多看了一眼的桌子 → 是\n");
    s.push_str("  **每一条都必须标，一条都不许漏**；最多 12 条。\n");
    s.push_str("第二步：把第一步里所有「→ 否」的，改写成伏笔，每行一条：〔伏笔〕<东西或话题>\n");
    s.push_str("  （一条「否」都没有 → 只输出一行「无」，下一行一句原因）\n");
    s.push_str("写法：只写东西/话题本身，不写谁做了什么，不出现人名和「我/你/他/她」，10 字以内为好，最长 20 字。\n");
    s.push_str("不要为了凑数硬找；第一步里不要写〔伏笔〕，只有第二步写。");
    s
}
async fn strip_for_scan(s: &str) -> String {
    let a = crate::relations::strip_director(s);
    let b = crate::memory::strip_marker(&a);
    let c = crate::director::strip_receipt(&b);
    let d = crate::stat_change::strip_line(&c);
    crate::promise::strip_line(&d)
}

#[tauri::command]
async fn scan_foreshadow_local(
    app: tauri::AppHandle,
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
) -> Result<LocalScanReport, String> {
    let lib_pool = pool.inner().clone();
    let cfg = ollama::load(&lib_pool).await;
    // 辅助项与主模型解耦（2026-10-31 用户澄清）：只要勾了「伏笔扫描走本地」就能扫，
    // 不需要同时把云端主力替换掉 —— 本地扫、云端写，是允许的组合。
    if !cfg.foreshadow_scan {
        return Err("还没勾「扫描伏笔走本地」（插件页 → Ollama 面板）".into());
    }
    ollama::probe(&cfg.base_url).await?;
    scan_foreshadow_core(
        &app,
        &storyId,
        ScanModel::Local(&cfg),
        local_scan_system_prompt(),
        "local",
        "foreshadow-local",
    )
    .await
}

/// 云端扫描伏笔（2026-11-07）：同一套分批 / 解析 / 去重，只把模型换成**主模型**（要花钱）。
///
/// 为什么值得有：本地 7B/9B 的判别力有限（§一之补 10 的双规制讲过），
/// 云端那档能判「有没有被消化」；代价是每章一次请求 —— 所以结果同样**只进提议**，由人挑。
#[tauri::command]
async fn scan_foreshadow_cloud(
    app: tauri::AppHandle,
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
) -> Result<LocalScanReport, String> {
    let lib_pool = pool.inner().clone();
    scan_foreshadow_core(
        &app,
        &storyId,
        ScanModel::Cloud(&lib_pool),
        cloud_scan_system_prompt(),
        "cloud",
        "foreshadow-cloud",
    )
    .await
}

/// 扫描时「调谁」—— 本地 Ollama 与云端主模型只有这一点不同。
enum ScanModel<'a> {
    Local(&'a crate::ollama::Cfg),
    Cloud(&'a SqlitePool),
}

async fn scan_call_model(
    model: &ScanModel<'_>,
    system: &str,
    user: &str,
) -> Result<String, String> {
    match model {
        // 本地：单步提示词，额度 1200（中间产物 + 候选）
        ScanModel::Local(cfg) => crate::ollama::chat_once(cfg, system, user, 1200).await,
        // 云端：两步提示词；call_summary_model 自带「关思考 + 空正文诊断 + 重试一次」
        ScanModel::Cloud(pool) => crate::timeline::call_summary_model(pool, system, user).await,
    }
}

/// 扫描的共用主体（2026-11-07 从 local 版抽出）：分批 / 前情窗口 / 解析 / 去重 / 进度事件。
async fn scan_foreshadow_core(
    app: &tauri::AppHandle,
    storyId: &str,
    model: ScanModel<'_>,
    system: String,
    source: &str,
    event: &str,
) -> Result<LocalScanReport, String> {
    // 调试记录里要写清「这一轮用的是哪个模型」：本地取配置里的名字，云端标明是云端
    let model_name = match &model {
        ScanModel::Local(c) => c.model.clone(),
        ScanModel::Cloud(_) => "(云端主模型)".to_string(),
    };
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    let chapters = chapters::list_in(&pool, &branch)
        .await
        .map_err(|e| e.to_string())?;
    let total_chapters = chapters.len() as i64;
    if total_chapters == 0 {
        return Ok(LocalScanReport {
            rounds: 0,
            chapters: 0,
            added: 0,
            capped: false,
            note: "这个分支还没有章，无法扫描".into(),
        });
    }
    // 2026-11-03（v2 ①）：只取**有摘要的天**（id / 天名 / 摘要），按时间线排好；
    // 每一批再按"本批覆盖的天 + 往前 3 天"切窗口，不再把全史塞进提示词。
    let days: Vec<(i64, String, String)> = sqlx::query(
        "SELECT id, date_label, COALESCE(day_summary,'') FROM timeline_nodes
         WHERE COALESCE(node_type,'day')='day' ORDER BY sort_order, id",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| e.to_string())?
    .iter()
    .map(|r| {
        use sqlx::Row as _;
        (
            r.try_get::<i64, _>(0).unwrap_or(0),
            r.try_get::<String, _>(1).unwrap_or_default(),
            r.try_get::<String, _>(2).unwrap_or_default(),
        )
    })
    .filter(|(_, _, s)| !s.trim().is_empty())
    .collect();
    let system = local_scan_system_prompt();
    let mut added = 0i64;
    let mut rounds = 0i64;
    let mut capped = false;
    let mut note = String::new();
    // 已入库的候选（模糊去重用）
    let mut existing: Vec<String> = sqlx::query_scalar("SELECT text FROM foreshadows")
        .fetch_all(&pool)
        .await
        .unwrap_or_default();
    let mut i = 0usize;
    // 已发现的候选：**累积**最近 10 条，一直带在后续批次里（帮助跨批接续，但要求不要重复）
    let mut prev_found: Vec<String> = Vec::new();
    while i < chapters.len() {
        if added >= 20 {
            capped = true;
            break;
        }
        let end = (i + 1).min(chapters.len());
        let batch = &chapters[i..end];
        // 本批覆盖的节点 → 前情窗口（本批那几天 + 往前 3 天）
        let batch_ids: std::collections::HashSet<i64> = batch
            .iter()
            .flat_map(|c| c.node_ids.iter().copied())
            .collect();
        let window = crate::foreshadow::context_window(&days, &batch_ids, 3);
        let mut user = String::from("【前情摘要】\n");
        if window.is_empty() {
            user.push_str("（这一段前面没有摘要，直接看原文）\n");
        } else {
            for i in window {
                let (_, label, s) = &days[i];
                user.push_str(&format!("- {}：{}\n", label, s.trim()));
            }
        }
        if !prev_found.is_empty() {
            user.push_str(
                "\n【前面几批已发现的候选】（累积最近 10 条；只用来接续判断，不要重复列出来）\n",
            );
            for c in &prev_found {
                user.push_str(&format!("- {}\n", c));
            }
        }
        // 2026-11-03：一批只有一章 → 不再告诉模型"这是第几章"，也不让它写章号。
        // 归属由后端绑定（下方 cid = Some(batch[0].id)），模型只需要找东西。
        user.push_str("\n【本批章节原文】\n");
        for c in batch {
            user.push_str(&format!("\n【第 {} 章 {}】\n", c.order_no, c.title));
            for nid in &c.node_ids {
                let rows = sqlx::query(
                    "SELECT role, content FROM messages WHERE node_id = ?1 ORDER BY id",
                )
                .bind(nid)
                .fetch_all(&pool)
                .await
                .map_err(|e| e.to_string())?;
                for m in &rows {
                    use sqlx::Row as _;
                    let role: String = m.try_get(0).unwrap_or_default();
                    let body: String = m.try_get(1).unwrap_or_default();
                    let clean = strip_for_scan(&body).await;
                    if clean.trim().is_empty() {
                        continue;
                    }
                    user.push_str(&format!(
                        "[{}] {}\n",
                        if role == "user" { "用户" } else { "AI" },
                        clean.trim()
                    ));
                }
            }
        }
        if user.chars().count() > 20_000 {
            user = user.chars().take(20_000).collect::<String>();
            user.push_str("\n…（本批输入过长，后面截断）");
        }
        rounds += 1;
        let _ = app.emit(event, serde_json::json!({
            "round": rounds, "from": batch[0].order_no, "to": batch[batch.len()-1].order_no,
            "total": total_chapters, "rounds_total": local_scan_rounds(total_chapters), "added": added,
        }));
        // 把这次调用写进 debug_requests（node_id 为 NULL）：开发者工具「请求快照」能直接看到模型原话，
        // 排查“规则扫得到、本地扫不到”这种问题时不用靠猜（2026-10-31）。
        let mut reply_raw = match scan_call_model(&model, system.as_str(), &user).await {
            Ok(v) => v,
            Err(e) => {
                let _ = sqlx::query(
                    "INSERT INTO debug_requests(node_id, model, system_prompt, history_json, user_text, ai_reply, status, error) \
                     VALUES(NULL, ?1, ?2, '', ?3, '', 'error', ?4)",
                )
                .bind(&model_name).bind(&system).bind(&user).bind(&e)
                .execute(&pool).await;
                return Err(e);
            }
        };
        // 模型偶尔回空串（2026-11-01 实测第 2 轮）；补一次“只输出行”的提醒，别再整批空跑
        if reply_raw.trim().is_empty() {
            let retry_user = format!("{}\n\n（上一次你没有输出任何内容。请按格式输出：若干 〔伏笔〕… 行，或一行「无」+ 一句原因。）", user);
            reply_raw = scan_call_model(&model, system.as_str(), &retry_user).await?;
        }
        if reply_raw.trim().is_empty() {
            let _ = sqlx::query(
                "INSERT INTO debug_requests(node_id, model, system_prompt, history_json, user_text, ai_reply, status) \
                 VALUES(NULL, ?1, ?2, '', ?3, '', 'empty')",
            )
            .bind(&model_name).bind(&system).bind(&user)
            .execute(&pool).await;
        }
        // 把这次调用写进 debug_requests（node_id 为 NULL）：开发者工具「请求快照」能直接看到模型原话。
        let _ = sqlx::query(
            "INSERT INTO debug_requests(node_id, model, system_prompt, history_json, user_text, ai_reply, status) \
             VALUES(NULL, ?1, ?2, '', ?3, ?4, 'ok')",
        )
        .bind(&model_name).bind(&system).bind(&user).bind(&reply_raw)
        .execute(&pool).await;
        let reply = reply_raw;
        let mut texts: Vec<String> = foreshadow::parse_local_lines(&reply)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        // 2026-11-03：模型会「标了 12 条否却只写 1 条伏笔」（用户实测 #119），让它补它还不回（#120）。
        // 兜底：第一步里「→ 否」的条目本身是它自己判过的结论，缺的直接补进来。
        let no_lines = foreshadow::no_lines(&reply);
        let mut filled = 0usize;
        for d in no_lines {
            if texts.iter().any(|x| scan_core(x) == scan_core(&d)) {
                continue;
            }
            texts.push(d);
            filled += 1;
        }
        let missed = if filled > 0 {
            format!(
                "（模型只写 {} 条，另 {filled} 条取自第一步原文）",
                texts.len() - filled
            )
        } else {
            String::new()
        };
        // 本轮**处理过的**候选（含兜底补进来的），下一批带着它们当上下文
        let found_now: Vec<String> = texts.clone();
        for text in texts {
            if added >= 20 {
                capped = true;
                break;
            }
            // 一批只有一章 → 归属直接绑定，不再看模型写没写章号（它写错也不影响）。
            let cid = Some(batch[0].id);
            // 模糊去重（2026-11-01）：比“核”而不是整串 —— 「把话咽了回去。」与
            // 「【样例】第 7 天的夜里，把话咽了回去。」算同一件事。
            let core = scan_core(&text);
            if core.chars().count() >= 4
                && existing.iter().any(|e| {
                    let c = scan_core(e);
                    c == core || c.contains(&core) || core.contains(&c)
                })
            {
                continue;
            }
            foreshadow::create_in(&pool, &branch, &text, cid, None, 3, "proposed", source)
                .await
                .map_err(|e| e.to_string())?;
            existing.push(text.clone());
            added += 1;
        }
        // 累积：最近 10 条一直带着（早期候选不会因为某一轮没找到就被丢掉）
        accumulate_prev_found(&mut prev_found, &found_now, 10);
        let (items, marked) = foreshadow::checklist_balance(&reply);
        let mut gap = if items > marked {
            format!("（第一步列了 {items} 条、只标了 {marked} 条——可能漏判）")
        } else {
            String::new()
        };
        gap.push_str(&missed);
        note.push_str(&format!(
            "第{}轮 第{}章{}\n",
            rounds, batch[0].order_no, gap
        ));
        i = end;
    }
    Ok(LocalScanReport {
        rounds,
        chapters: total_chapters,
        added,
        capped,
        note,
    })
}
/// 请求快照（2026-10-31）：只读查看“当时发给模型的原文”
/// 请求快照只给开发构建用（用户版不关心“当时传了什么”）。
fn dev_snapshot_guard() -> Result<(), String> {
    if cfg!(debug_assertions) {
        Ok(())
    } else {
        Err("请求快照只在开发构建里可用".into())
    }
}

/// 双池对比预览（2026-11-13）：同一个故事，**同一份数据**，分别按「全局视角」和「角色视角」
/// 拼一遍 system 提示词，只读、不调模型、不写库。
///
/// 用途：参数页与开发者工具里看"角色视角到底少了什么、省了多少字"。
/// 边界（界面上也要写）：**只对比 system 段**（排版规则 / 数据字典 / 世界 / 前史 / 角色 / 关系）；
/// 尾部块（当前模式、数值与当下、关键记忆、示例对话、导演指令…）每轮现拼，不在这里比。
#[tauri::command]
async fn preview_prompt_pair(
    storyId: String,
    aiRole: Option<String>,
    myRole: Option<String>,
) -> Result<serde_json::Value, String> {
    use sqlx::Row as _; // try_get 需要 Row trait
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let lib_pool = db::library_pool().await.map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    let time_origin: String = sqlx::query_scalar("SELECT time_origin FROM stories WHERE id = ?1")
        .bind(&storyId)
        .fetch_optional(&lib_pool)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let prologue = match storyId.trim().parse::<i64>() {
        Ok(sid) => db::story_prologue(&lib_pool, sid).await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let ai = aiRole.unwrap_or_default();
    let my = myRole.unwrap_or_default();
    // 「自由」和空一样算"没指定扮演者"（界面上「自由」= 没选），否则会把角色卡筛成空
    let unset = |s: &str| s.trim().is_empty() || s.trim() == "自由";
    let mut ai = ai;
    let mut my = my;
    if unset(&ai) {
        ai = db::get_config(&pool, "play.ai_role")
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
    }
    if unset(&my) {
        my = db::get_config(&pool, "play.my_role")
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
    }
    if unset(&ai) {
        ai.clear();
    }
    if unset(&my) {
        my.clear();
    }
    let (global, role) = generate_stream::prompt::build_system_prompt_pair(
        &pool,
        &branch,
        &time_origin,
        &prologue,
        &ai,
        &my,
    )
    .await
    .map_err(|e| e.to_string())?;
    // 2026-11-20：预览要**复现最近一次真实请求的 @焦点**。否则带 @ 的那一轮，
    // 预览按扮演者（ai_role）选人、真实按 @ 选人 —— 漂移护栏必然报红（用户实测把"预期差异"当成了失败）。
    // `user_text` 存在调试记录里，解析规则与前端 `useGeneration` 的 `/@([^\s@，。、！？]+)/` 一致。
    let last = sqlx::query("SELECT id, node_id, tail_block, COALESCE(user_text,'') FROM debug_requests ORDER BY id DESC LIMIT 1")
        .fetch_optional(&pool)
        .await
        .ok()
        .flatten();
    let last_focus = last
        .as_ref()
        .map(|r| generate_stream::prompt::focus_of(&r.try_get::<String, _>(3).unwrap_or_default()))
        .unwrap_or_default();
    let tail_global = generate_stream::tail_view::build_tail_scope_view(
        &pool,
        &crate::memory::memories_dir(&storyId),
        &storyId,
        &branch,
        generate_stream::prompt::PromptScope::default(),
        &ai,
        &last_focus,
        "",
    )
    .await
    .map_err(|e| e.to_string())?;
    let tail_role = generate_stream::tail_view::build_tail_scope_view(
        &pool,
        &crate::memory::memories_dir(&storyId),
        &storyId,
        &branch,
        generate_stream::prompt::PromptScope {
            role: &ai,
            my_role: &my,
        },
        &ai,
        &last_focus,
        "",
    )
    .await
    .map_err(|e| e.to_string())?;
    // 2026-11-15：关键记忆按「关系组」单独成第③段（a×b 与 b×a 同一组；无归属的卡 = 全局组）
    let mem_all = crate::memory::list_for_ancestors_in(
        &crate::memory::memories_dir(&storyId),
        &crate::memory::ancestors_of(&storyId, &branch).await,
    );
    let mut memory_groups: Vec<serde_json::Value> = Vec::new();
    for (names, cards) in crate::memory::group_by_participants(&mem_all) {
        let text = crate::memory::render_block_for(&cards, 1200, true).unwrap_or_default();
        // 卡片正文（只给界面"展开看"用，**不进提示词** —— 提示词里只有上面那行压缩摘要）
        let bodies: Vec<serde_json::Value> = cards
            .iter()
            .map(|c| {
                serde_json::json!({
                    "label": c.label,
                    "day": c.day_label,
                    "kind": c.kind,
                    "body": crate::memory::body_for_view(c),
                })
            })
            .collect();
        memory_groups.push(serde_json::json!({
            "names": names,
            "label": if names.is_empty() { "全局（无归属）".to_string() } else { names.join(" × ") },
            "count": cards.len(),
            "text": text,
            "cards": bodies,
        }));
    }

    // 2026-11-14 漂移护栏：拿**最近一次真实请求**的 tail_block 当对照物。
    // 预览是"另抄一份"的选择逻辑（见 tail_view.rs 的说明），抄错了这里会对不上。
    //
    // 2026-11-19 修漂移护栏：原来只取 `LENGTH(tail_block)` 和预览的**三块子集**比字数，
    // 口径根本不是一个东西（真实尾部还有当前模式 / 篇幅 / 约束 / 导演 / 世界书…），
    // 故事一大就必然报警（实测：真实 1273 字 vs 预览 459/264，差 814）。现在把 tail_block
    // **原文**带回去，由前端逐行核对"预览里这一行在真实尾部里存不存在"。
    let last_req = {
        match last {
            Some(r) => {
                let block: String = r.try_get::<String, _>(2).unwrap_or_default();
                serde_json::json!({
                    "id": r.try_get::<i64, _>(0).unwrap_or(0),
                    "node_id": r.try_get::<i64, _>(1).unwrap_or(0),
                    "tail_chars": block.chars().count(),
                    // 兜底截断：快照最多几 KB，这里只是防异常大的旧记录把预览撑爆
                    "tail_block": block.chars().take(20000).collect::<String>(),
                })
            }
            None => serde_json::Value::Null,
        }
    };

    let pack = |text: &str| {
        serde_json::json!({
            "text": text,
            "chars": text.chars().count(),
            "tokens": crate::tokens::estimate(text),
        })
    };
    Ok(serde_json::json!({
        "ai_role": ai,
        "my_role": my,
        "global": pack(&global),
        "role": pack(&role),
        "memory_groups": memory_groups,
        "last_request": last_req,
        "last_focus": last_focus,
        "tail_global": pack(&tail_global),
        "tail_role": pack(&tail_role),
    }))
}

#[tauri::command]
async fn list_prompt_snapshots(
    storyId: String,
    limit: Option<i64>,
) -> Result<Vec<snapshots::SnapshotRow>, String> {
    dev_snapshot_guard()?;
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    snapshots::list_in(&pool, limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_prompt_snapshot(
    storyId: String,
    snapshotId: i64,
) -> Result<Option<snapshots::SnapshotDetail>, String> {
    dev_snapshot_guard()?;
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    snapshots::get_in(&pool, snapshotId)
        .await
        .map_err(|e| e.to_string())
}
/// 伏笔（2026-10-30 阶段③）：手标 + AI 提议 + 逾期现算。
#[tauri::command]
async fn list_foreshadows(storyId: String) -> Result<Vec<foreshadow::Foreshadow>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    foreshadow::list_in(&pool, &branch)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_foreshadow(
    storyId: String,
    text: String,
    plantedChapterId: Option<i64>,
    plantedNodeId: Option<i64>,
    windowChapters: Option<i64>,
    status: Option<String>,
    source: Option<String>,
) -> Result<i64, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    fore_shadow_create(
        &pool,
        &branch,
        &text,
        plantedChapterId,
        plantedNodeId,
        windowChapters,
        status,
        source,
    )
    .await
}

async fn fore_shadow_create(
    pool: &sqlx::SqlitePool,
    branch: &Option<String>,
    text: &str,
    chapter: Option<i64>,
    node: Option<i64>,
    window: Option<i64>,
    status: Option<String>,
    source: Option<String>,
) -> Result<i64, String> {
    foreshadow::create_in(
        pool,
        branch,
        text,
        chapter,
        node,
        window.unwrap_or(3),
        &status.unwrap_or_else(|| "planted".into()),
        &source.unwrap_or_else(|| "manual".into()),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_foreshadow(
    storyId: String,
    foreshadowId: i64,
    status: Option<String>,
    text: Option<String>,
    windowChapters: Option<i64>,
    payoffChapterId: Option<i64>,
) -> Result<bool, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    foreshadow::update_in(
        &pool,
        foreshadowId,
        status.as_deref(),
        text.as_deref(),
        windowChapters,
        payoffChapterId,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_foreshadow(storyId: String, foreshadowId: i64) -> Result<bool, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    foreshadow::delete_in(&pool, foreshadowId)
        .await
        .map_err(|e| e.to_string())
}
/// 日结（2026-10-29）：点「下一天」时给这一天收尾 —— 补日摘要 + 结算作息三态。
/// 没有剧情直接跳过（不调模型）。
#[tauri::command]
async fn close_day(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    nodeId: i64,
) -> Result<timeline::CloseDayResult, String> {
    let lib_pool = pool.inner().clone();
    timeline::close_day(&lib_pool, &storyId, nodeId).await
}
/// 第五批：删除单条消息（失败重发时撤掉孤儿用户消息 / 清理半截回复）
#[tauri::command]
async fn delete_message(storyId: String, messageId: i64) -> Result<(), String> {
    let node = timeline::delete_message(&storyId, messageId)
        .await
        .map_err(|e| e.to_string())?;
    // 2026-12-16（E-UI-49）：桌面删了消息 → 广播给手机；手机正在看那天就重拉
    if let Some(node_id) = node {
        crate::trace_ts(&format!(
            "[mobile] changed 广播（删）story={storyId} node={node_id} msg={messageId}"
        ));
        crate::gen_bus::notify_changed(&storyId, node_id);
    }
    Ok(())
}

#[tauri::command]
async fn update_message(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    messageId: i64,
    content: String,
) -> Result<(), String> {
    let node = timeline::update_message(&storyId, messageId, &content)
        .await
        .map_err(|e| e.to_string())?;
    // 2026-12-16（E-UI-49）：桌面改了消息 → 同样广播给手机
    if let Some(node_id) = node {
        crate::trace_ts(&format!(
            "[mobile] changed 广播（改）story={storyId} node={node_id} msg={messageId}"
        ));
        crate::gen_bus::notify_changed(&storyId, node_id);
    }
    // 2026-11-19：改历史剧情也算最近编辑
    if let Err(e) = db::touch_story(pool.inner(), &storyId).await {
        eprintln!("[lib] 更新故事最近编辑时间失败：{e}");
    }
    Ok(())
}

/// C 子项（时间流逝）：在**指定天数**插入 day 节点（用户点日历/时间线上的"时间流逝"区间条时调用）
#[tauri::command]
async fn create_node_at_day(
    storyId: String,
    dayNo: i64,
    branchId: Option<String>,
) -> Result<timeline::TimelineNode, String> {
    timeline::create_node_at_day_with(&storyId, dayNo, Some(branchId))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_interlude_node(
    storyId: String,
    branchId: Option<String>,
) -> Result<timeline::TimelineNode, String> {
    timeline::create_interlude_node_with(&storyId, Some(branchId))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_timeline_node(storyId: String, nodeId: i64) -> Result<(), String> {
    timeline::delete_timeline_node(&storyId, nodeId)
        .await
        .map_err(|e| e.to_string())?;
    // 2026-12-17（E-UI-49 续）：删整天也通知手机（删单条 / 改内容已有；删整天之前漏了）
    crate::trace_ts(&format!(
        "[mobile] changed 广播（删天）story={storyId} node={nodeId}"
    ));
    crate::gen_bus::notify_changed(&storyId, nodeId);
    Ok(())
}

// ===== D 子项：日摘要 / 阶段摘要 =====

/// 为指定节点生成日摘要（force=true 时覆盖已固化摘要；默认幂等，已有则跳过）
#[tauri::command]
async fn generate_day_summary(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    nodeId: i64,
    force: Option<bool>,
) -> Result<Option<String>, String> {
    let lib_pool = pool.inner().clone();
    timeline::generate_day_summary(&lib_pool, &storyId, nodeId, force.unwrap_or(false)).await
}

/// 当天对话到量后自动生成/刷新当天日摘要（阈值：AI 回复条数，默认 20）
#[tauri::command]
async fn maybe_auto_day_summary(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    nodeId: i64,
    minReplies: Option<i64>,
) -> Result<Option<String>, String> {
    let lib_pool = pool.inner().clone();
    timeline::maybe_auto_day_summary(&lib_pool, &storyId, nodeId, minReplies.unwrap_or(20)).await
}

/// ⑥ 阶段摘要（C 层）：攒够若干天（`PHASE_MIN_DAYS`）后，把**最老的一段**日摘要滚成一段阶段摘要。
///
/// 触发点与日摘要相同（回复完成后，前端顺手调一次）；幂等，不够天数时返回 `null`，前端静默忽略。
/// ⑥ 手动压缩阶段摘要（用户点「压缩」）：可以指定本次用多少天（x），
/// 不传则用配置里的默认值。返回覆盖区间与摘要正文，供界面回显。
/// 摘要管理（导演监视器）：列出本故事的阶段摘要
/// 摘要管理：清理重叠的阶段摘要（保留最新一条）
#[tauri::command]
async fn dedupe_phase_rows(storyId: String) -> Result<usize, String> {
    timeline::dedupe_phase_rows(&storyId).await
}

/// 构建信息：版本 + 编译时间（界面用它显示"我跑的是哪一版"）
/// 「🗄 数据管理」：存储概览（只读）
/// 数据管理：读"调试记录自动保留多少条"
#[tauri::command]
async fn data_debug_max(pool: tauri::State<'_, SqlitePool>) -> Result<i64, String> {
    Ok(generate_stream::debug_max_rows(pool.inner()).await)
}

/// 数据管理：设置"调试记录自动保留多少条"（10 ~ 100000）
#[tauri::command]
async fn data_set_debug_max(pool: tauri::State<'_, SqlitePool>, rows: i64) -> Result<i64, String> {
    let n = rows.clamp(10, 100_000);
    crate::db::set_config(
        pool.inner(),
        generate_stream::CFG_DEBUG_MAX_ROWS,
        &n.to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(n)
}

/// C3「🔍 回顾试算」：给一句话，看会带哪几天、为什么（只算不注入）
#[tauri::command]
async fn recall_explain(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    text: String,
    nodeId: Option<i64>,
) -> Result<Vec<recall::ExplainRow>, String> {
    let lib_pool = pool.inner().clone();
    let story_pool = crate::story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = crate::branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    recall::explain(&story_pool, &branch, &lib_pool, &text, nodeId.unwrap_or(0))
        .await
        .map_err(|e| e.to_string())
}

/// C3：这句话**会不会触发**自动回顾（试算页用来区分"会注入"和"只是打分参考"）
#[tauri::command]
fn recall_intent(text: String) -> serde_json::Value {
    let it = recall::detect_intent(&text);
    serde_json::json!({ "is_recall": it.is_recall, "clues": it.clues, "day": it.day })
}

/// C3：读当前回顾权重
#[tauri::command]
async fn recall_get_weights(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<recall::RecallWeights, String> {
    Ok(recall::load_weights(pool.inner()).await)
}

/// C3：保存回顾权重（整套存，避免半套）
#[tauri::command]
async fn recall_set_weights(
    pool: tauri::State<'_, SqlitePool>,
    weights: recall::RecallWeights,
) -> Result<(), String> {
    let json = serde_json::to_string(&weights).map_err(|e| e.to_string())?;
    crate::db::set_config(pool.inner(), recall::CFG_RECALL_WEIGHTS, &json)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn data_overview() -> Result<data_admin::DataOverview, String> {
    data_admin::overview().await
}

/// 数据管理：清理调试记录（保留最新 `keep` 条，0 = 全清）
#[tauri::command]
async fn data_clean_debug(keep: i64) -> Result<data_admin::CleanResult, String> {
    data_admin::clean_debug_requests(keep).await
}

/// 数据管理：清空日志
#[tauri::command]
async fn data_clean_logs() -> Result<data_admin::CleanResult, String> {
    data_admin::clean_logs().await
}

/// 数据管理：删孤儿项目目录
#[tauri::command]
async fn data_clean_orphans() -> Result<data_admin::CleanResult, String> {
    data_admin::clean_orphans().await
}

/// 数据管理：删旧备份（keepLatest=true 时只留最新一份）
#[tauri::command]
async fn data_clean_backups(keepLatest: bool) -> Result<data_admin::CleanResult, String> {
    data_admin::clean_backups(keepLatest).await
}

#[tauri::command]
fn get_build_info() -> serde_json::Value {
    let ts: u64 = env!("DW_BUILD_TS").parse().unwrap_or(0);
    // 把 unix 秒转成 "YYYY-MM-DD HH:MM:SS"（本地时区近似：直接给 UTC+8 偏移，
    // 这里只用于"哪一版"的辨识，不参与任何业务逻辑）
    let (y, mo, d, h, mi, se) = epoch_to_local(ts);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "build_ts": ts,
        "build_time": format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{se:02}"),
    })
}

/// unix 秒 → (年, 月, 日, 时, 分, 秒)，按 UTC+8 输出（仅用于显示）
fn epoch_to_local(secs: u64) -> (i32, u32, u32, u32, u32, u32) {
    let t = secs as i64 + 8 * 3600;
    let days = t.div_euclid(86400);
    let rem = t.rem_euclid(86400);
    let (h, mi, se) = (
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
    );
    // 民用历法换算（Howard Hinnant 的 days_from_civil 反解）
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y } as i32;
    (y, m, d, h, mi, se)
}

/// 摘要管理：已压缩 / 未压缩 / 还能压几段（2026-11-02）
#[tauri::command]
async fn phase_plan_stats(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    minDays: Option<usize>,
) -> Result<timeline::PhasePlanStats, String> {
    let lib_pool = pool.inner().clone();
    timeline::phase_plan_stats(&lib_pool, &storyId, minDays).await
}

#[tauri::command]
async fn list_phase_rows(storyId: String) -> Result<Vec<timeline::PhaseRow>, String> {
    timeline::list_phase_rows(&storyId).await
}

/// 摘要管理：删除一条阶段摘要
#[tauri::command]
async fn delete_phase_row(storyId: String, id: i64) -> Result<bool, String> {
    timeline::delete_phase_row(&storyId, id).await
}

#[tauri::command]
async fn run_phase_summary(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    minDays: Option<usize>,
    saveAsDefault: Option<bool>,
) -> Result<Option<timeline::PhaseMade>, String> {
    let lib_pool = pool.inner().clone();
    // 把界面上的 x 记住（下次自动压缩也用它）—— 用户"想要可调整"的核心诉求
    if let (Some(n), Some(true)) = (minDays, saveAsDefault) {
        if let Err(e) =
            crate::db::set_config(&lib_pool, timeline::CFG_PHASE_MIN_DAYS, &n.to_string()).await
        {
            eprintln!("[lib] 保存阶段摘要最小天数失败：{e}");
        }
    }
    timeline::run_phase_summary_report(&lib_pool, &storyId, minDays).await
}

/// 读/写"攒够多少天再压缩"
#[tauri::command]
async fn get_phase_min_days(pool: tauri::State<'_, SqlitePool>) -> Result<usize, String> {
    Ok(timeline::phase_min_days_cfg(pool.inner()).await)
}

#[tauri::command]
async fn maybe_auto_phase_summary(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
) -> Result<Option<String>, String> {
    let lib_pool = pool.inner().clone();
    timeline::generate_phase_summary(&lib_pool, &storyId).await
}

/// 补齐历史节点的日摘要（幂等）：切节点 / 回复完成后调用，返回 成功列表 + 失败原因
#[tauri::command]
async fn backfill_day_summaries(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    currentNodeId: i64,
) -> Result<timeline::BackfillReport, String> {
    let lib_pool = pool.inner().clone();
    timeline::backfill_day_summaries(&lib_pool, &storyId, currentNodeId).await
}

// ===== 第二批 · ② 检查 =====

/// 本地规则检查（零 API 成本）：只查纯结构问题
#[tauri::command]
async fn check_board_struct(storyId: String, board: String) -> Result<check::CheckReport, String> {
    match board.as_str() {
        "characters" => check::struct_characters(&storyId).await,
        "world" => check::struct_world(&storyId).await,
        _ => Err(format!("未知板块：{board}")),
    }
}

/// AI 检查：查语法 / 歧义 / 关系数值与类型矛盾；每轮输出更新后的完整建议集
#[tauri::command]
async fn check_board_ai(
    pool: tauri::State<'_, SqlitePool>,
    _storyId: String,
    board: String,
    content: String,
    previous: Option<String>,
    userInput: Option<String>,
) -> Result<check::CheckReport, String> {
    let lib_pool = pool.inner().clone();
    check::check_board_ai(
        &lib_pool,
        &board,
        &content,
        &previous.unwrap_or_default(),
        &userInput.unwrap_or_default(),
    )
    .await
}

/// 一键替换：白名单校验 → 打快照 → 逐条执行（校验不通过则一条都不执行）
#[tauri::command]
async fn apply_check_patch(
    storyId: String,
    items: Vec<check::PatchItem>,
) -> Result<Vec<String>, String> {
    check::apply_check_patch(&storyId, &items).await
}

/// 第三批：自动分析剧情演进（回复后静默调用；纯本地规则，不调 API）
/// 本场表演标签（最近一轮 AI 回复里抽到的动作/情绪）。
#[tauri::command]
async fn perform_latest(storyId: String, nodeId: i64) -> Result<Option<serde_json::Value>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    match perform::latest(&pool, nodeId).await {
        Ok(Some((p, at))) => Ok(Some(serde_json::json!({
            "actions": p.actions,
            "emotions": p.emotions,
            "at": at,
        }))),
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// 表演标签词表（动作 + 情绪）。前端**不自己维护一份** —— 词表只在后端，
/// 避免前后端两份漂移（回顾词典就出过这个事故）。
#[tauri::command]
async fn perform_lexicon() -> Result<serde_json::Value, String> {
    let emotions: Vec<serde_json::Value> = perform::EMOTIONS
        .iter()
        .map(|(w, g, c, bg)| serde_json::json!({"word": w, "group": g, "color": c, "bg": bg}))
        .collect();
    let actions: Vec<serde_json::Value> = perform::ACTIONS
        .iter()
        .map(|(w, g)| serde_json::json!({"word": w, "group": g}))
        .collect();
    Ok(serde_json::json!({"emotions": emotions, "actions": actions}))
}

// ===== v3.4：关键记忆（一个事件一个 Markdown 文档）=====
//
// 记忆由系统从剧情里提炼（`evolution::analyze_evolution_in` 里抓取），
// **没有"新建"入口** —— 用户只能查看、改正文、删（纠错用）。

/// 赦免请求（2026-10-27）：发一条"请求她原谅"的元对话（不进剧情历史）。
#[tauri::command]
async fn request_pardon(
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    costId: i64,
    extra: String,
    aiName: String,
    myName: String,
) -> Result<pardon::PardonRequest, String> {
    let lib_pool = pool.inner().clone();
    pardon::request_pardon(&lib_pool, &storyId, costId, &extra, &aiName, &myName).await
}

/// 确认赦免：**必须她已同意**；生效后 excused=1 + 关系回补一半。
#[tauri::command]
async fn apply_pardon(
    storyId: String,
    costId: i64,
    aiName: String,
    myName: String,
) -> Result<String, String> {
    pardon::apply_pardon(&storyId, costId, &aiName, &myName).await
}

/// 列出当前分支的赦免请求（界面按 message_id 挂到对应 AI 回复下面）。
#[tauri::command]
async fn list_pardon_requests(
    storyId: String,
    nodeId: Option<i64>,
) -> Result<Vec<pardon::PardonRequest>, String> {
    pardon::list_requests(&storyId, nodeId).await
}

/// 导演代价账本（2026-10-27）：最近 N 条（类型 / 理由 / 分值 / 天）+ 累计。
///
/// 参数按**AI 扮演者**取账：换个人就是另一本账（"她记着的仇"不该跨角色合并）。

/// 三维数值账本（2026-10-29）：最近 N 条变化（哪一项 / 多少 / 什么类型 / 撤没撤）。
#[tauri::command]
async fn list_stat_changes(
    storyId: String,
    characterId: Option<i64>,
) -> Result<Vec<stat_change::ChangeRow>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    stat_change::list_in(&pool, &branch, characterId, 50)
        .await
        .map_err(|e| e.to_string())
}

/// 撤销一条数值变化：反向写一行 + 原行 revoked（单条；夹 0~100）。
#[tauri::command]
async fn undo_stat_change(
    storyId: String,
    changeId: i64,
) -> Result<stat_change::UndoResult, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    stat_change::undo_in(&pool, changeId).await
}
/// 关系强度账本（2026-10-29）：最近 N 条变化（谁 / 多少 / 哪来的 / 撤没撤）。
#[tauri::command]
async fn list_relation_changes(
    storyId: String,
    relationId: Option<i64>,
) -> Result<Vec<relation_ledger::ChangeRow>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    relation_ledger::list_in(&pool, &branch, relationId, 50)
        .await
        .map_err(|e| e.to_string())
}

/// 撤销一条关系强度变化：反向写一行 + 原行标 revoked（单条撤销，不做整天回滚）。
#[tauri::command]
async fn undo_relation_change(
    storyId: String,
    changeId: i64,
) -> Result<relation_ledger::UndoResult, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    relation_ledger::undo_in(&pool, changeId).await
}
#[tauri::command]
async fn list_director_costs(
    storyId: String,
    characterName: String,
    currentNodeId: Option<i64>,
) -> Result<director::Ledger, String> {
    director::ledger(&storyId, &characterName, 30, currentNodeId).await
}

/// 撤销一笔导演代价：**直接删掉**（记错了 / 规则判歪了）。
#[tauri::command]
async fn delete_director_cost(storyId: String, costId: i64) -> Result<(), String> {
    director::delete(&storyId, costId).await
}

#[tauri::command]
async fn memory_list(storyId: String) -> Result<Vec<serde_json::Value>, String> {
    let rows = memory::list_all(&storyId);
    Ok(rows
        .into_iter()
        .map(|m| {
            serde_json::json!({
                "id": m.id,
                "kind": m.kind,
                "label": m.label,
                "day_label": m.day_label,
                "branch": m.branch,
                "importance": m.importance,
                "promise_state": m.promise_state,
                "body": m.body,
                "created_at": m.created_at,
                // 2026-11-18：v3.16 的多参与者归属。记忆弹窗按角色分组全靠它。
                "characters": m.characters,
                // 写卡时 AI 演的是谁（正文里 `[AI]` 的所指）；老卡为空 = 退回 characters 顺序
                "ai_side": m.ai_side,
            })
        })
        .collect())
}

/// 手动改承诺状态（2026-10-30，A 方案）：待兑现 / 已兑现 / 未兑现
#[tauri::command]
async fn memory_promise_state(storyId: String, id: String, state: String) -> Result<bool, String> {
    let dir = memory::memories_dir(&storyId);
    memory::set_promise_state_in(&dir, &id, &state)
}

#[tauri::command]
async fn memory_update(storyId: String, id: String, body: String) -> Result<(), String> {
    memory::update_body(&storyId, &id, &body)
}

#[tauri::command]
async fn memory_delete(storyId: String, id: String) -> Result<(), String> {
    memory::delete(&storyId, &id)
}

/// 导出：`<exports>/key-memories/<故事>_<时间戳>/`（与"故事导出"同一个根目录）
///
/// 2026-11-18：多一个 `character` —— 传了就只导**含这个角色**的卡，文件夹名带上角色名；
/// 不传/空串 = 导全部（老行为，留着给以后别的入口用）。
#[tauri::command]
async fn memory_export(
    storyId: String,
    storyTitle: String,
    character: Option<String>,
) -> Result<(String, usize), String> {
    match character
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
    {
        Some(ch) => memory::export_for_character(&storyId, &storyTitle, &ch),
        None => memory::export_all(&storyId, &storyTitle),
    }
}

#[tauri::command]
async fn auto_analyze_evolution(storyId: String, nodeId: i64) -> Result<(usize, usize), String> {
    evolution::auto_analyze(&storyId, nodeId).await
}

/// RAG ①：列出可「🔍 回顾」的天（本分支可见 + 有日摘要）
#[tauri::command]
async fn list_recall_days(
    storyId: String,
    nodeId: Option<i64>,
) -> Result<Vec<recall::RecallDay>, String> {
    let pool = story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let branch = branch::resolve_branch(&storyId, &None)
        .await
        .unwrap_or(None);
    recall::list_days(&pool, &branch, nodeId.unwrap_or(0))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn generate_story_reply_stream(
    app: tauri::AppHandle,
    pool: tauri::State<'_, SqlitePool>,
    storyId: String,
    nodeId: i64,
    userText: String,
    mode: String,
    myRole: String,
    aiRole: String,
    focusRole: String,
    // v3.4：导演监视器「当前角色卡」的焦点角色名（示例对话第③优先级；不传则为空）
    exampleOwner: Option<String>,
    tags: String,
    constraints: String,
    lengthLevel: String,
    memory: bool,
    recallDays: Option<Vec<i64>>,
    requestId: String,
) -> Result<(), String> {
    let lib_pool = pool.inner().clone();
    // v3.4：示例对话第③优先级（导演监视器焦点角色），不传就当空串
    let panel_focus = exampleOwner.unwrap_or_default();
    generate_stream::generate_reply_streaming(
        app,
        &lib_pool,
        &storyId,
        nodeId,
        &userText,
        &mode,
        &myRole,
        &aiRole,
        &focusRole,
        &panel_focus,
        &tags,
        &constraints,
        &lengthLevel,
        memory,
        recallDays.as_deref().unwrap_or(&[]),
        &requestId,
    )
    .await
}

/// 第五批（《现状说明》5.2）：**停止正在进行的生成**。
///
/// 前端在发送时生成一个 `requestId`（UUID），点「停止」时带着同一个 id 调这里。
/// 后端把该任务标记为已取消，流式循环在下一个 chunk 处退出，
/// 并给前端发 `chat-cancelled`（界面把已生成的部分标成"已停止"而不是"已完成"）。
///
/// 返回 `true` = 找到了任务并已请求取消；`false` = 任务已结束（或 id 不对）。
///
/// 2026-12-05（E-UI-38）：`false` 时额外**放掉生成总线上那条还没开跑的登记** ——
/// 手机 POST 会先登记再让桌面执行，桌面要是没接住（敏感词被拦 / 没打开故事…），
/// 手机上会永远停在"正在生成"、再发永远 409。手机端「停止」和桌面端"没接住"都走这条路。
#[tauri::command]
async fn cancel_generation(requestId: String) -> Result<bool, String> {
    let found = gen_cancel::cancel(&requestId);
    if !found {
        // `abort` 只对"当前那一条"生效，不会误伤别的生成
        gen_bus::abort(&requestId);
    }
    Ok(found)
}

/// 手机端那条请求**被桌面拒了**时，把理由送到手机上（E-UI-39，2026-12-07）。
///
/// 为什么需要这条路：手机 POST 是**异步递交**的（立刻回 200 + requestId），桌面收到
/// `mobile-send` 之后才可能发现"故事不对 / 敏感词被拦"—— 那时 200 早就回过了。
/// 没有它，手机只能收到一个没有理由的 `cancel`，用户看到的就是"消息发出去又没了"。
///
/// `gen_bus::fail` 只对"当前那一条"生效，乱传 id 不会误伤别人的生成。
#[tauri::command]
async fn mobile_reject(requestId: String, reason: String) -> Result<bool, String> {
    gen_bus::fail(&requestId, &reason);
    Ok(true)
}

#[derive(serde::Serialize)]
struct DebugRequest {
    id: i64,
    node_id: Option<i64>,
    model: Option<String>,
    system_prompt: String,
    /// 尾部「上下文更新」块（当前模式 / 篇幅 / 数值与状态 / 聚焦 / 约束 / 时空 / 导演指令）；老快照为空
    tail_block: Option<String>,
    /// 本次实际使用的预算口径（前端不再自己硬编码算，直接读这几项）
    context_window: i64,
    reserve_ratio: f64,
    max_tokens: i64,
    safety_margin: i64,
    input_budget: i64,
    /// 本次保留了几天的原文（B 子项：跨天历史）
    day_window: i64,
    /// 每天各取几条上限，逗号分隔（如 "10,10,7"）
    day_n: String,
    /// 本次由预算倒推出来的 N（每日条数，用于界面显示"现在的 N 值"）
    n_value: i64,
    /// 单条消息平均 token（界面按不同窗口重算 N 时要用）
    avg_msg_tokens: i64,
    history_json: String,
    user_text: String,
    ai_reply: Option<String>,
    estimated_tokens: i64,
    /// API 实际返回的 prompt token 数（0 = 没拿到，老记录 / 上游没开 include_usage）
    prompt_tokens: i64,
    completion_tokens: i64,
    n_used: i64,
    status: String,
    error: Option<String>,
    created_at: String,
}

#[tauri::command]
async fn list_debug_requests(storyId: String) -> Result<Vec<DebugRequest>, String> {
    use sqlx::Row;
    let path = story_db::story_db_path(&storyId);
    let opts = sqlx::sqlite::SqliteConnectOptions::from_str(&format!("sqlite:{}", path.display()))
        .map_err(|e| e.to_string())?;
    let pool = sqlx::SqlitePool::connect_with(opts)
        .await
        .map_err(|e| e.to_string())?;
    let _ = sqlx::query(
        "CREATE TABLE IF NOT EXISTS debug_requests (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            node_id INTEGER, model TEXT, system_prompt TEXT NOT NULL,
            tail_block TEXT,
            context_window INTEGER NOT NULL DEFAULT 0,
            reserve_ratio REAL NOT NULL DEFAULT 0,
            max_tokens INTEGER NOT NULL DEFAULT 0,
            safety_margin INTEGER NOT NULL DEFAULT 0,
            input_budget INTEGER NOT NULL DEFAULT 0,
            day_window INTEGER NOT NULL DEFAULT 0,
            day_n TEXT NOT NULL DEFAULT '',
            n_value INTEGER NOT NULL DEFAULT 0,
            avg_msg_tokens INTEGER NOT NULL DEFAULT 0,
            history_json TEXT NOT NULL, user_text TEXT NOT NULL, ai_reply TEXT,
            estimated_tokens INTEGER NOT NULL DEFAULT 0, n_used INTEGER NOT NULL DEFAULT 0,
            prompt_tokens INTEGER NOT NULL DEFAULT 0, completion_tokens INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'ok', error TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
        )",
    )
    .execute(&pool)
    .await;
    // 老库补列（幂等）
    let _ = sqlx::query("ALTER TABLE debug_requests ADD COLUMN tail_block TEXT")
        .execute(&pool)
        .await;
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN context_window INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    let _ =
        sqlx::query("ALTER TABLE debug_requests ADD COLUMN reserve_ratio REAL NOT NULL DEFAULT 0")
            .execute(&pool)
            .await;
    let _ =
        sqlx::query("ALTER TABLE debug_requests ADD COLUMN max_tokens INTEGER NOT NULL DEFAULT 0")
            .execute(&pool)
            .await;
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN safety_margin INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN input_budget INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    let _ =
        sqlx::query("ALTER TABLE debug_requests ADD COLUMN day_window INTEGER NOT NULL DEFAULT 0")
            .execute(&pool)
            .await;
    let _ = sqlx::query("ALTER TABLE debug_requests ADD COLUMN day_n TEXT NOT NULL DEFAULT ''")
        .execute(&pool)
        .await;
    let _ = sqlx::query("ALTER TABLE debug_requests ADD COLUMN n_value INTEGER NOT NULL DEFAULT 0")
        .execute(&pool)
        .await;
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN avg_msg_tokens INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    // 2026-10-28：记录 API 实际 usage（用来校准 tokens::estimate）
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN prompt_tokens INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    let _ = sqlx::query(
        "ALTER TABLE debug_requests ADD COLUMN completion_tokens INTEGER NOT NULL DEFAULT 0",
    )
    .execute(&pool)
    .await;
    let rows = sqlx::query(
        "SELECT id, node_id, model, system_prompt, tail_block,
                context_window, reserve_ratio, max_tokens, safety_margin, input_budget,
                day_window, day_n, n_value, avg_msg_tokens,
                history_json, user_text, ai_reply,
                estimated_tokens, n_used, status, error, created_at,
                prompt_tokens, completion_tokens
         FROM debug_requests ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in &rows {
        out.push(DebugRequest {
            id: r.try_get(0).map_err(|e: sqlx::Error| e.to_string())?,
            node_id: r.try_get(1).map_err(|e: sqlx::Error| e.to_string())?,
            model: r.try_get(2).map_err(|e: sqlx::Error| e.to_string())?,
            system_prompt: r.try_get(3).map_err(|e: sqlx::Error| e.to_string())?,
            tail_block: r.try_get(4).map_err(|e: sqlx::Error| e.to_string())?,
            context_window: r.try_get(5).map_err(|e: sqlx::Error| e.to_string())?,
            reserve_ratio: r.try_get(6).map_err(|e: sqlx::Error| e.to_string())?,
            max_tokens: r.try_get(7).map_err(|e: sqlx::Error| e.to_string())?,
            safety_margin: r.try_get(8).map_err(|e: sqlx::Error| e.to_string())?,
            input_budget: r.try_get(9).map_err(|e: sqlx::Error| e.to_string())?,
            day_window: r.try_get(10).map_err(|e: sqlx::Error| e.to_string())?,
            day_n: r.try_get(11).map_err(|e: sqlx::Error| e.to_string())?,
            n_value: r.try_get(12).map_err(|e: sqlx::Error| e.to_string())?,
            avg_msg_tokens: r.try_get(13).map_err(|e: sqlx::Error| e.to_string())?,
            history_json: r.try_get(14).map_err(|e: sqlx::Error| e.to_string())?,
            user_text: r.try_get(15).map_err(|e: sqlx::Error| e.to_string())?,
            ai_reply: r.try_get(16).map_err(|e: sqlx::Error| e.to_string())?,
            estimated_tokens: r.try_get(17).map_err(|e: sqlx::Error| e.to_string())?,
            n_used: r.try_get(18).map_err(|e: sqlx::Error| e.to_string())?,
            status: r.try_get(19).map_err(|e: sqlx::Error| e.to_string())?,
            error: r.try_get(20).map_err(|e: sqlx::Error| e.to_string())?,
            created_at: r.try_get(21).map_err(|e| e.to_string())?,
            prompt_tokens: r.try_get(22).unwrap_or(0),
            completion_tokens: r.try_get(23).unwrap_or(0),
        });
    }
    Ok(out)
}

#[tauri::command]
async fn clear_debug_requests(storyId: String) -> Result<(), String> {
    let path = story_db::story_db_path(&storyId);
    let opts = sqlx::sqlite::SqliteConnectOptions::from_str(&format!("sqlite:{}", path.display()))
        .map_err(|e| e.to_string())?;
    let pool = sqlx::SqlitePool::connect_with(opts)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query("DELETE FROM debug_requests")
        .execute(&pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn analyze_evolution(
    storyId: String,
    nodeId: i64,
) -> Result<evolution::EvolutionReport, String> {
    evolution::analyze_evolution(&storyId, nodeId).await
}

#[tauri::command]
async fn list_proposals(storyId: String) -> Result<Vec<evolution::Proposal>, String> {
    evolution::list_proposals(&storyId).await
}

/// 演进判定的开关：`"model"`（默认）或 `"rules"`（纯关键词，应急回退）。
/// 2026-11-30：模型复核的入口 —— 切 rules 就是 11-29 之前的老行为，不用发版。
#[tauri::command]
async fn get_evolution_judge() -> Result<String, String> {
    let lib = db::library_pool().await.map_err(|e| e.to_string())?;
    Ok(db::get_config(&lib, evolution::judge::CONFIG_KEY)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "model".to_string()))
}

#[tauri::command]
async fn set_evolution_judge(mode: String) -> Result<(), String> {
    let m = mode.trim().to_string();
    if m != "model" && m != "rules" {
        return Err(format!("只接受 model / rules，收到：{m}"));
    }
    let lib = db::library_pool().await.map_err(|e| e.to_string())?;
    db::set_config(&lib, evolution::judge::CONFIG_KEY, &m)
        .await
        .map_err(|e| e.to_string())
}

/// 一条判定记录（devtools 的「演进判定」页用）
#[derive(serde::Serialize)]
struct JudgeRow {
    id: i64,
    node_id: i64,
    kind: String,
    verdict: String,
    why: String,
    matched: String,
    model: String,
    created_at: String,
}

/// 读判定记录。`no` / `unclear` 也在里面 ——
/// "为什么这次没提案"和"为什么又提案"是**同一个需求**：我要能看见它怎么想的。
#[tauri::command]
async fn list_evolution_judges(
    storyId: String,
    limit: Option<i64>,
) -> Result<Vec<JudgeRow>, String> {
    let pool = crate::story_db::open_story_pool(&storyId)
        .await
        .map_err(|e| e.to_string())?;
    let rows = sqlx::query(
        "SELECT id, node_id, kind, verdict, why, matched, model, created_at
         FROM evolution_judges ORDER BY id DESC LIMIT ?1",
    )
    .bind(limit.unwrap_or(50).clamp(1, 500))
    .fetch_all(&pool)
    .await
    .map_err(|e| e.to_string())?;
    use sqlx::Row;
    Ok(rows
        .iter()
        .map(|r| JudgeRow {
            id: r.try_get(0).unwrap_or(0),
            node_id: r.try_get(1).unwrap_or(0),
            kind: r.try_get(2).unwrap_or_default(),
            verdict: r.try_get(3).unwrap_or_default(),
            why: r.try_get(4).unwrap_or_default(),
            matched: r.try_get(5).unwrap_or_default(),
            model: r.try_get(6).unwrap_or_default(),
            created_at: r.try_get(7).unwrap_or_default(),
        })
        .collect())
}

/// **测试注入**：不依赖 AI 剧情信号，直接造一条待确认提案（验证拍板流程用）
#[tauri::command]
async fn selftest_inject_proposal(storyId: String, nodeId: Option<i64>) -> Result<String, String> {
    evolution::inject_test_proposal(&storyId, nodeId).await
}

/// ⑤-B：批量落地选中的设定变更（整批打一个快照，可回滚）
#[tauri::command]
async fn confirm_proposals_batch(storyId: String, groupIds: Vec<i64>) -> Result<String, String> {
    evolution::confirm_proposals_batch(&storyId, groupIds).await
}

/// ⑤-B：批量拒绝选中的设定变更
#[tauri::command]
async fn reject_proposals_batch(storyId: String, groupIds: Vec<i64>) -> Result<String, String> {
    evolution::reject_proposals_batch(&storyId, groupIds).await
}

/// ⑤-B：读/写「设定变更是否必须先拍板」开关（默认 true）
#[tauri::command]
async fn get_evolution_require_approval(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<bool, String> {
    match db::get_config(pool.inner(), "evolution.require_approval").await {
        Ok(Some(v)) => {
            let v = v.trim().to_ascii_lowercase();
            Ok(!(v == "false" || v == "0" || v == "off" || v == "no"))
        }
        _ => Ok(true),
    }
}

#[tauri::command]
async fn set_evolution_require_approval(
    pool: tauri::State<'_, SqlitePool>,
    on: bool,
) -> Result<(), String> {
    db::set_config(
        pool.inner(),
        "evolution.require_approval",
        if on { "true" } else { "false" },
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn confirm_proposal_group(storyId: String, groupId: i64) -> Result<String, String> {
    evolution::confirm_proposal_group(&storyId, groupId).await
}

#[tauri::command]
async fn reject_proposal_group(storyId: String, groupId: i64) -> Result<String, String> {
    evolution::reject_proposal_group(&storyId, groupId).await
}

#[tauri::command]
async fn list_snapshots(storyId: String) -> Result<Vec<evolution::Snapshot>, String> {
    evolution::list_snapshots(&storyId).await
}

#[tauri::command]
async fn rollback_snapshot(
    app: tauri::AppHandle,
    storyId: String,
    version: i64,
) -> Result<String, String> {
    if !confirm_destructive(
        &app,
        "回滚设定",
        &format!("将把故事 {storyId} 的设定回滚到版本 V{version}，当前设定会被整表替换。"),
    ) {
        return Err("已取消（原生确认未通过）".into());
    }
    evolution::rollback_snapshot(&storyId, version).await
}

/// 第五批 ②：回滚前的差异预览。
/// 回滚是破坏性操作（现存设定会被整表替换），界面必须先拿到差异清单再让用户确认。
#[tauri::command]
async fn preview_snapshot(
    storyId: String,
    version: i64,
) -> Result<evolution::SnapshotDiff, String> {
    evolution::preview_snapshot(&storyId, version).await
}

/// 第五批 ②：把临时设定版本**转为永久**（用户"想留住这个版本"时点）。
#[tauri::command]
async fn keep_snapshot(storyId: String, version: i64) -> Result<String, String> {
    evolution::keep_snapshot(&storyId, version).await
}

/// 第五批 ③：**设定当前分支**（界面切换分支时调用一次）。
///
/// 设计取舍：与其给二十个命令都加 `branchId` 参数（容易漏传、漏传就静默读到主线），
/// 不如"**一个地方设定，其余命令自动沿用**"：
/// 分支存在 `stories.current_branch_id` 里，后端各处通过 `branch::resolve_branch` 读取。
/// 这样新增命令时**默认就是分支正确的**，不依赖调用方记得传参。
#[tauri::command]
async fn set_current_branch(storyId: String, branchId: Option<String>) -> Result<(), String> {
    branch::set_current_branch(&storyId, &branchId).await
}

/// 第五批 ④：分支改名 + 备注（管理平行故事）。
#[tauri::command]
async fn rename_branch(
    storyId: String,
    branchId: String,
    name: String,
    note: String,
) -> Result<(), String> {
    branch::rename_branch(&storyId, &branchId, &name, &note).await
}

/// 第五批 ③：删除分支（只删这条分支自己的东西；共享历史/主线/分叉点一律不动）。
///
/// 会被拒绝的情况：**别的分支以它的节点为分叉点**（删了那些分支就断了）。
#[tauri::command]
async fn delete_branch(
    app: tauri::AppHandle,
    storyId: String,
    branchId: String,
) -> Result<String, String> {
    if !confirm_destructive(
        &app,
        "删除分支",
        &format!("将删除分支 {branchId} 自己新增的节点与设定（共享历史不动）。"),
    ) {
        return Err("已取消（原生确认未通过）".into());
    }
    branch::delete_branch(&storyId, &branchId).await
}

/// 第五批 ③：查询当前分支（`null` = 主线；界面启动时用它恢复上次所在分支）。
#[tauri::command]
async fn get_current_branch(storyId: String) -> Result<Option<String>, String> {
    branch::resolve_branch(&storyId, &None).await
}

/// 第五批 ③：创建故事分支（事务内复制世界状态）。
#[tauri::command]
async fn create_branch(
    storyId: String,
    name: String,
    forkNodeId: i64,
) -> Result<branch::Branch, String> {
    branch::create_branch(&storyId, &name, forkNodeId).await
}

/// 第五批 ③：列出某故事的全部分支（主线不在此列表）。
#[tauri::command]
async fn list_branches(storyId: String) -> Result<Vec<branch::Branch>, String> {
    branch::list_branches(&storyId).await
}

/// 第五批 ②（B）：直接编辑设定前自动存一个临时版本（界面在保存角色/关系/世界观前调用）。
#[tauri::command]
async fn make_edit_backup(storyId: String, what: String) -> Result<i64, String> {
    evolution::make_edit_backup(&storyId, &what).await
}

/// 第五批 ②：清掉某故事的临时设定版本（界面上的"立即清理"按钮用）。
#[tauri::command]
async fn purge_temporary_snapshots(app: tauri::AppHandle, storyId: String) -> Result<i64, String> {
    if !confirm_destructive(
        &app,
        "清理临时版本",
        "将删除这条分支上全部**临时**设定版本（永久版本不受影响）。",
    ) {
        return Err("已取消（原生确认未通过）".into());
    }
    evolution::purge_temporary_snapshots(&storyId).await
}

#[tauri::command]
async fn list_audit_logs(storyId: String) -> Result<Vec<evolution::AuditLog>, String> {
    evolution::list_audit_logs(&storyId).await
}

#[tauri::command]
async fn list_event_logs(storyId: String) -> Result<Vec<evolution::EventLogItem>, String> {
    evolution::list_event_logs(&storyId).await
}

/// TXT 导出：按节点范围/模式过滤导出剧情到 exports\story\，返回文件路径。
#[tauri::command]
async fn export_story_txt(
    storyId: String,
    nodeIds: Vec<i64>,
    modeFilter: String,
    scopeLabel: String,
) -> Result<String, String> {
    export::export_story_txt(&storyId, &nodeIds, &modeFilter, &scopeLabel).await
}

/// Markdown 导出（对话加工为引用块）。
#[tauri::command]
async fn export_story_md(
    storyId: String,
    nodeIds: Vec<i64>,
    modeFilter: String,
    scopeLabel: String,
) -> Result<String, String> {
    export::export_story_md(&storyId, &nodeIds, &modeFilter, &scopeLabel).await
}

/// HTML 导出（浅色阅读主题单文件）。
#[tauri::command]
async fn export_story_html(
    storyId: String,
    nodeIds: Vec<i64>,
    modeFilter: String,
    scopeLabel: String,
) -> Result<String, String> {
    export::export_story_html(&storyId, &nodeIds, &modeFilter, &scopeLabel).await
}

/// **无论日志插件是否启用、是否把 stderr 重定向，都能被看见**的输出。
///
/// 为什么需要它：`tauri_plugin_log` 会接管日志，把 `eprintln!` 也写进文件 ——
/// release 版里用户从控制台就**什么都看不到**，只剩"窗口一闪即关"（实测如此）。
/// 这个函数直接写 stderr fd 且**同时**追加到数据目录下的启动日志文件，
/// 保证任何时候都能拿到诊断信息。
fn trace(msg: &str) {
    use std::io::Write;
    // ① 直写 stderr（绕过任何日志库的重定向）
    let line = format!("[dreamweaver] {msg}\n");
    let _ = std::io::stderr().write_all(line.as_bytes());
    let _ = std::io::stderr().flush();
    // ② 同时落盘（用户复制文件给我就行）
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths::logs_root().join("startup-trace.log"))
    {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 带毫秒时间戳的 trace（诊断"手机同步延迟"之类：对比"广播时刻"和"手机来拉数据"的时刻）。
/// 时间戳 = Unix epoch 毫秒（UTC）；读日志时自己换算本地时间。
pub(crate) fn trace_ts(msg: &str) {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    trace(&format!("[ts={ms}] {msg}"));
}

/// 装一个 panic 钩子：把 panic 信息也写进上面那份日志（release 版默认看不到 panic）。
fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        trace(&format!("PANIC: {info}"));
        prev(info);
    }));
}

/// 启动失败时**必须让用户看见**（依据《现状说明》5.1）。
///
/// 旧行为是 `.expect("初始化 library.db 失败")` —— 在 release 版（日志插件只在 debug 注册）
/// 下，程序会**直接消失**：没有对话框、没有提示、没有日志。
/// 打包后双击（当前目录可能是 `C:\Program Files`，不可写）就正好踩这个。
///
/// 现在：写一份崩溃日志（尽力而为）+ 弹原生对话框说明原因与数据目录 + 返回 Err 让启动中止。
fn fatal_startup(app: &tauri::AppHandle, what: &str, detail: &str) {
    let root = paths::data_root();
    let hint = format!(
        "{what}\n\n原因：{detail}\n\n数据目录：{data_root}\n\n\
         可以把这份数据目录复制到有写权限的位置，然后用环境变量 {env} 指过去：\n\
         （在启动前设置 {env}=D:\\某个有写权限的目录）\n\n日志目录候选的可写状态：\n{cands}",
        data_root = root.display(),
        cands = paths::logs_candidates_report(),
        env = "DREAMWEAVER_DATA_DIR"
    );
    // 崩溃日志：即使对话框弹不出来也留下线索（写不了就算了，不能因为日志再崩一次）。
    // 用 `paths::logs_root()` —— 它是**经过可写性探测的**兜底目录，
    // 直接写 `<数据根>/logs` 在这类环境里必然失败。
    let log_path = paths::logs_root().join("startup-error.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(
        &log_path,
        format!(
            "[{}] {what}\n{detail}\n数据目录：{}\n日志目录：{}\n候选可写状态：\n{}",
            chrono_like_stamp(),
            root.display(),
            paths::logs_root().display(),
            paths::logs_candidates_report()
        ),
    );
    eprintln!("[startup] 崩溃日志已写：{}", log_path.display());
    eprintln!("[startup][FATAL] {what} —— {detail}（数据目录 {root:?}）");
    // 原生对话框（tauri-plugin-dialog 在 setup 里先于数据库初始化注册）
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    app.dialog()
        .message(hint)
        .title("织梦机 · 启动失败")
        .kind(MessageDialogKind::Error)
        .blocking_show();
}

/// 不引入 chrono：本地时间的可读时间戳（够日志用）
fn chrono_like_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("epoch {secs}")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // ===== dev 构建：给 WebView2 一个**独立**的配置目录 =====
    //
    // 实测事故（2026-10-21）：`npm run tauri dev` 启动时直接 panic：
    //   Failed to setup app: failed to create webview: WebView2 error:
    //   WindowsError(Error { code: HRESULT(0x800700AA), message: "请求的资源在使用中。" })
    //
    // 原因：dev 与正式版**同一个 bundle id** → 同一个 WebView2 配置目录
    // `%LOCALAPPDATA%\com.guchenxi.story-weaver\EBWebView`。
    // 只要正式版还开着（或刚关、WebView2 进程还没退干净），dev 就去抢同一份 profile → ERROR_BUSY。
    //
    // 现在 dev 用 `EBWebView-dev`，两边可以同时开、互不影响。
    // **只在 debug 构建生效**，正式版行为一点没变。
    // 目录选在哪很关键：**不能**用 `%LOCALAPPDATA%\<bundle id>\`。
    // 实测（2026-10-21）：那台机器上该目录**不允许新建子目录**（os error 5 拒绝访问），
    // 于是 `create_dir_all` 失败 → 回落到默认 profile → WebView2 报 0x800700AA「资源在使用中」，
    // dev 直接起不来。同样的坑 lib.rs 里日志插件已经踩过一次（见 setup 里那段注释）。
    //
    // `paths::temp_root()` 本身就是"多级探测、挑一个真能写的"，所以用它。
    #[cfg(debug_assertions)]
    {
        let dir = paths::temp_root().join("EBWebView-dev");
        match std::fs::create_dir_all(&dir) {
            Ok(()) => {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &dir);
                trace(&format!("WebView2 配置目录（dev）= {}", dir.display()));
            }
            Err(e) => {
                trace(&format!(
                    "dev WebView2 目录创建失败 {}：{e}（继续用默认目录，可能与已装的正式版撞车）",
                    dir.display()
                ));
            }
        }
    }

    tauri::Builder::default()
        // 2026-11-05：立绘改用专用协议，`assetProtocol.scope=["**"]` 那个已知风险收窄。
        // 这个协议**只认素材库目录里的文件名**，见 portrait_protocol 模块头的三条边界。
        .register_uri_scheme_protocol("portrait", |_ctx, request| {
            portrait_protocol::serve(request.uri().path())
        })
        .setup(|app| {
            install_panic_hook();
            trace("=== setup 开始 ===");
            // ===== 启动第一步：把数据目录建出来 =====
            //
            // 为什么必须最先做：日志插件的**默认目标是 `%LOCALAPPDATA%\<bundle id>\logs`**，
            // 而本机那条路径**拒绝访问**（os error 5）→ 插件初始化失败 → setup 报错 → 进程 panic
            // （exit code 101，用户实测"打不开"）。而且它发生在 `fatal_startup` 之前，
            // 所以连我们的错误对话框都来不及弹 —— 只能靠"先建目录 + 显式指定日志目录"避免。
            for d in [paths::data_root(), paths::logs_root(), paths::temp_root()] {
                if let Err(e) = paths::ensure_dir(&d) {
                    trace(&format!("创建目录失败 {}：{e}", d.display()));
                }
            }
            trace(&format!("数据根 = {}", paths::data_root().display()));
            trace(&format!("日志根 = {}", paths::logs_root().display()));

            // 先把 dialog 插件装上：后面任何失败都能弹对话框告诉用户（而不是无声消失）
            app.handle().plugin(tauri_plugin_dialog::init())?;

            // ===== 主窗口由**我们自己**创建，不走 Tauri 的默认建窗 =====
            //
            // 安全审计 2026-10-30 · F-07：Tauri 在调 setup 钩子**之前**就按配置建窗口
            // （tauri/app.rs 的 `setup()`：`for window_config in ...`），建失败时它直接
            // `panic!("Failed to setup app: {e}")` —— 用户看到的是"窗口一闪即没"，
            // 连 fatal_startup 的对话框都轮不到（那一刻 dialog 插件也还没注册）。
            //
            // 所以 tauri.conf.json 里该窗口标了 `"create": false`，改由这里建：
            // 失败就走同一条"写崩溃日志 + 弹原生对话框 + 优雅退出"的路径。
            // **必须在数据库初始化之前**：第二个实例要在这里就失败退出，
            // 不能让它先把临时快照之类的数据动一遍再死。
            {
                let cfg = app.config().app.windows.first().cloned();
                match cfg {
                    Some(cfg) => {
                        if let Err(e) = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)
                            .and_then(|b| b.build())
                        {
                            fatal_startup(
                                app.handle(),
                                "无法创建主窗口（多半是另一个实例正开着，占用了 WebView2 配置目录）",
                                &e.to_string(),
                            );
                            std::process::exit(1);
                        }
                    }
                    None => {
                        fatal_startup(app.handle(), "配置里没有窗口", "tauri.conf.json 的 app.windows 为空");
                        std::process::exit(1);
                    }
                }
            }

            // 日志插件是**可选**的：它装不上（目录不可写）时**绝不能让应用起不来**。
            //
            // 实测事故：用户机器上日志默认目标 `%LOCALAPPDATA%\<bundle id>\logs` 拒绝访问
            // → 插件初始化失败 → setup 报错 → panic（exit code 101），**界面都出不来**。
            // 现在：先探测一个真正可写的目录；仍失败就跳过日志插件，只提示一次。
            if cfg!(debug_assertions) {
                let log_dir = paths::logs_root();   // 已做多级兜底
                // ⚠ 关键：`Builder::default()` 里**预置了两个 target**
                // （`Stdout` + `LogDir`，后者 = `%LOCALAPPDATA%\<bundle id>\logs`），
                // 而 `.target()` 是**追加**不是替换 —— 于是即使我们指定了自己的目录，
                // 插件仍会去建那个写不了的默认目录 → 初始化失败（实测 os error 5）。
                //
                // 正确做法：**先用 `clear_targets()` 清掉预置**，再设我们的目录。
                let mut log_builder = tauri_plugin_log::Builder::default()
                    .level(log::LevelFilter::Info)
                    .clear_targets();
                log_builder = log_builder.target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Folder {
                        path: log_dir.clone(),
                        file_name: None,
                    },
                ));
                match app.handle().plugin(log_builder.build()) {
                    Ok(_) => trace(&format!("日志插件已启用，目录 = {}", log_dir.display())),
                    Err(e) => {
                        // **不返回错误**：没有日志也要能用
                        trace(&format!("日志插件启用失败（忽略，应用继续）：{e}"));
                        trace(&format!("各候选目录的可写状态：\n{}", paths::logs_candidates_report()));
                    }
                }
            }

            // 第五批「路径模型」修复：数据在"开发期位置"时**先搬过来**（只搬一次，失败不阻断）。
            match paths::migrate_legacy_once() {
                Ok(Some(from)) => eprintln!("[startup] 已把数据从旧位置迁移过来：{}", from.display()),
                Ok(None) => {}
                Err(e) => eprintln!("[startup] 迁移旧数据失败（忽略，继续用新位置）：{e}"),
            }
            eprintln!(
                "[startup] 数据目录 = {}（可用环境变量 DREAMWEAVER_DATA_DIR 覆盖）",
                paths::data_root().display()
            );

            // 初始化 library.db 并注入 State。
            // **失败不再 expect**（那会让程序无声消失）—— 改成弹对话框 + 写日志 + 中止启动。
            trace("开始初始化数据库…");
            let pool = match tauri::async_runtime::block_on(db::init_library_db()) {
                Ok(p) => p,
                Err(e) => {
                    // **优雅退出**：弹对话框说明原因 + 打印数据目录与候选可写状态，
                    // 然后 exit(1)。不再 `return Err` —— 那会让 Tauri 再 panic 一次，
                    // 用户看到的是崩溃而不是"哪里出了问题、怎么解决"。
                    fatal_startup(app.handle(), "无法初始化数据库", &e.to_string());
                    std::process::exit(1);
                }
            };
            app.manage(pool.clone());
            trace("数据库就绪，即将进入事件循环（窗口随后创建）");

            // 手机端要能"把消息递给前端执行"，所以这里存一份 app handle
            set_app_handle(app.handle());

            // 手机端远程访问（feat/ios-remote，2026-12-01）：只读 HTTP 服务。
            // **后台 task**，启动失败（端口被占 / 环境不支持）只打日志，绝不影响桌面主流程。
            tauri::async_runtime::spawn(async {
                mobile::start().await;
            });

            // ===== 安全：清掉配置表里**历史遗留的明文 API Key** =====
            //
            // 早期实现把 Key 明文写进 `configs`（`portrait.cloud_api_key` 等）。
            // 现在 Key 只进系统凭据库，所以升级上来时要把表里那份搬走并删除 ——
            // 否则明文会一直躺在 `library.db` 里，跟着备份/分享一起泄漏。
            //
            // 必须在**任何取 Key 的动作之前**跑完；失败只记日志，绝不阻断启动。
            {
                let lib_pool = pool.clone();
                let (n, notes) = tauri::async_runtime::block_on(keys::scrub_legacy_plaintext(&lib_pool));
                if n > 0 {
                    for line in &notes {
                        trace(&format!("[安全] {line}"));
                    }
                    trace(&format!("[安全] 已清理 {n} 处历史明文 Key"));
                }
            }
            // 第五批 ②：清掉**上一次运行**遗留的"临时设定版本"（回滚前的自动备份）。
            // 这就是"临时版本退出即失效"的实现点 —— 临时版本只在本会话内有意义。
            // 失败只记日志，绝不阻断启动。
            tauri::async_runtime::spawn(async move {
                match evolution::purge_all_temporary_snapshots().await {
                    Ok(n) if n > 0 => eprintln!("[startup] 已清理上次运行遗留的临时设定版本 {n} 个"),
                    Ok(_) => {}
                    Err(e) => eprintln!("[startup] 清理临时设定版本失败（忽略）：{e}"),
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            dev::dev_export_text,
            dev::dev_export_diagnostics,
            dev::dev_seed_sample,
            dev::dev_health_check,
            dev::dev_inject_summary,
            dev::dev_inject_proposal,
            dev::dev_rollback,
            dev::dev_snapshots,
            dev::dev_status,
            dev::dev_create_test_story,
            update_story_prologue, get_config, set_config,
            keychain::set_api_key, keychain::delete_api_key, main_model_key_status,
            list_stories, create_story, delete_story,
            list_characters, create_character, update_character, delete_character, character_usage,
            list_world_settings, create_world_setting, update_world_setting, delete_world_setting, detect_world_conflicts,
            list_relations, create_relation, update_relation, delete_relation,
            test_api_connection,
            ensure_first_node, list_messages, create_message, create_node_at_day,
            list_timeline_nodes, create_next_day_node, update_message, delete_message, create_interlude_node, delete_timeline_node,
        generate_day_summary, close_day, maybe_auto_day_summary, maybe_auto_phase_summary, run_phase_summary, get_phase_min_days, phase_plan_stats, list_phase_rows, delete_phase_row, get_build_info, data_overview, recall_explain, recall_intent, recall_get_weights, recall_set_weights, data_debug_max, data_set_debug_max, data_clean_debug, data_clean_logs, data_clean_orphans, data_clean_backups, dedupe_phase_rows, backfill_day_summaries, check_board_struct, check_board_ai, apply_check_patch,
        auto_analyze_evolution,
        memory_list,
        list_director_costs, delete_director_cost,
        preview_prompt_pair, list_prompt_snapshots, get_prompt_snapshot,
        ollama_get, ollama_set, ollama_probe, ollama_test_chat, scan_foreshadow_local, scan_foreshadow_cloud,
        request_pardon, apply_pardon, list_pardon_requests,
        list_relation_changes, undo_relation_change,
        list_stat_changes, undo_stat_change,
        list_chapters, create_chapter, update_chapter, set_chapter_nodes, delete_chapter, list_unassigned_days,
        list_foreshadows, create_foreshadow, update_foreshadow, delete_foreshadow, scan_foreshadow_proposals,
        export_chapters,
        memory_update,
        memory_promise_state,
        memory_delete,
        memory_export,
        perform_lexicon,
        perform_latest,
        generator_list, generator_probe, generator_generate, generator_cleanup_temp, generator_list_temp,
        generator_ingest,
        generator_save_cloud_config, generator_get_cloud_config, generator_clear_cloud_key,
        stamp_ai_label,
            generate_story_reply_stream, list_recall_days,
            list_debug_requests, clear_debug_requests,
            analyze_evolution, list_proposals, confirm_proposal_group, confirm_proposals_batch, selftest_inject_proposal, reject_proposals_batch, get_evolution_require_approval, set_evolution_require_approval, reject_proposal_group,
    get_evolution_judge, set_evolution_judge, list_evolution_judges,
            cancel_generation,
            mobile_reject,
            create_branch, list_branches, delete_branch, rename_branch, set_current_branch, get_current_branch,
            list_snapshots, rollback_snapshot, preview_snapshot, make_edit_backup, keep_snapshot, purge_temporary_snapshots, list_audit_logs, list_event_logs,
            export_story_txt, export_story_md, export_story_html,
            portraits::portrait_list, portraits::portrait_import, portraits::portrait_create, portraits::portrait_bind,
            portraits::portrait_group_set, portraits::portrait_group_remove, portraits::portrait_tag_batch, portraits::portrait_tag_set, portraits::portrait_export, portraits::portrait_delete,
            portraits::portrait_update_params,
            mobile::mobile_status, mobile::mobile_regenerate, mobile::mobile_kick,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            // 2026-11-08：进程"无声退出"时没法判断是哪种原因（用户实测 exit code 0xffffffff）。
            // 把关键生命周期写进启动日志：正常关闭 = ExitRequested + Exit；被杀/崩溃 = 一条都没有。
            match event {
                tauri::RunEvent::ExitRequested { .. } => trace("[生命周期] ExitRequested（窗口全关了或有人请求退出）"),
                tauri::RunEvent::Exit => trace("[生命周期] Exit（进程正常退出）"),
                _ => {}
            }
        });
}

/// 第五批 ③：**直连真实数据库**验证"设定当前分支 → 读回"（ignored）。
///
/// 为什么单独写：用户实测发现 `stories.current_branch_id` 一直是 NULL ——
/// 说明"界面点分支 → 后端记住"这一环没生效。真实数据库才暴露得出来，
/// 临时库测不出（临时库的 library.db 是进程隔离的）。
/// 跑法：cargo test --lib live_current_branch_write -- --ignored --nocapture
#[cfg(test)]
mod live_branch_state_tests;

#[cfg(test)]
mod local_scan_round_tests {
    use super::local_scan_rounds;

    #[test]
    fn core_ignores_punctuation() {
        use super::scan_core;
        assert_eq!(scan_core("把话咽了回去。"), scan_core("把话咽了回去"));
        assert!(scan_core("【样例】第 7 天的夜里，把话咽了回去。").contains("把话咽了回去"));
    }

    #[test]
    fn rounds_are_integer() {
        // 2026-11-03：一批一章 → 轮数 == 章数
        assert_eq!(local_scan_rounds(0), 0);
        assert_eq!(local_scan_rounds(1), 1);
        assert_eq!(local_scan_rounds(2), 2, "2 章 = 2 轮（一批一章）");
        assert_eq!(local_scan_rounds(3), 3);
        assert_eq!(local_scan_rounds(5), 5);
        assert_eq!(local_scan_rounds(24), 24);
    }

    /// 2026-11-03（回退后重定）：两步式 —— 先一条一行「细节 → 是/否」，再把「否」写成伏笔。
    #[test]
    /// 2026-11-04（双规制）：本地模型走**单步**（只列，不判定）；两步式留给云端。
    #[test]
    fn local_prompt_is_single_step() {
        let p = super::local_scan_system_prompt();
        assert!(p.contains("〔伏笔〕"), "{p}");
        assert!(p.contains("6~10 条"), "要给条数范围：{p}");
        assert!(
            p.contains("坏写法") && p.contains("好写法"),
            "要有坏→好对照：{p}"
        );
        assert!(!p.contains("第一步"), "单步式不该有「第一步」：{p}");
        assert!(!p.contains("→ 否"), "单步式不做是/否判定：{p}");

        // 2026-11-07：云端扫描用**两步**提示词（本地仍是单步）
        let cloud = super::cloud_scan_system_prompt();
        assert!(
            cloud.contains("第一步") && cloud.contains("第二步"),
            "云端要两步：{cloud}"
        );
        assert!(cloud.contains("→ 否"), "判断贴在条目后面：{cloud}");
        assert!(p.contains("不要出现人名"), "{p}");
        assert!(
            p.contains("不许出现「用户」「AI」"),
            "输出里不许出现「用户」二字（用户 2026-11-04 要求）：{p}"
        );
    }

    /// 排障用：把扫描用的系统提示词原样打印出来（配合手工 curl 对比不同模型）。
    /// 跑法：cargo test --lib print_scan_prompt -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_scan_prompt() {
        let _ = std::fs::create_dir_all("../.tmp");
        std::fs::write("../.tmp/scan_system.txt", super::local_scan_system_prompt()).unwrap();
    }

    /// 两步式回复里，只有〔伏笔〕行会被收走（第一步的清单只是中间产物）。
    #[test]
    fn intermediate_steps_are_not_collected() {
        let reply = [
            "第一步：",
            "1. 一把旧钥匙",
            "2. 一句被打断的话",
            "第二步：",
            "1. 是",
            "2. 否",
            "第三步：",
            "〔伏笔〕没说完的那句话",
        ]
        .join("\n");
        let got = crate::foreshadow::parse_local_lines(&reply);
        assert_eq!(got.len(), 1, "只收第三步那一条：{got:?}");
        assert!(got[0].1.contains("没说完的那句话"));
    }
}

#[cfg(test)]
mod scan_accumulate_tests {
    use super::accumulate_prev_found;

    #[test]
    fn keeps_recent_candidates_without_duplicates() {
        let mut prev: Vec<String> = Vec::new();
        // 第一轮：两条候选 + 一条重复
        accumulate_prev_found(&mut prev, &["甲".into(), "乙".into(), "甲".into()], 10);
        assert_eq!(prev, vec!["甲", "乙"], "重复的不该进两次");
        // 第二轮：新的 + 旧的混着来，旧的不能重复追加
        accumulate_prev_found(&mut prev, &["乙".into(), "丙".into()], 10);
        assert_eq!(prev, vec!["甲", "乙", "丙"]);
    }

    #[test]
    fn caps_at_limit_dropping_oldest() {
        let mut prev: Vec<String> = Vec::new();
        let batch: Vec<String> = (0..12).map(|i| format!("候选{i}")).collect();
        accumulate_prev_found(&mut prev, &batch, 10);
        assert_eq!(prev.len(), 10, "上限 10 条");
        assert_eq!(prev[0], "候选2", "丢掉的是最老的两条");
        assert_eq!(prev[9], "候选11");
    }
}
