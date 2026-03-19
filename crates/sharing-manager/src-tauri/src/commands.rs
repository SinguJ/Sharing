//! Tauri 命令定义
//!
//! 供前端 invoke 调用的 Rust 函数：配置读写、服务启停、状态查询、本机 IP 等。

use sharing_core::Config;
use std::sync::atomic::{AtomicBool, Ordering};

/// 服务运行状态（原子布尔，供多线程安全访问）
static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);

/// 获取当前配置
///
/// 从配置文件加载并返回完整配置结构；按真实路径类型校正 `real_is_file` 并写回，避免旧数据把文件挂载当目录。
#[tauri::command]
pub fn get_config() -> Result<Config, String> {
    let mut config = Config::load().map_err(|e| e.to_string())?;
    let mut changed = false;
    for vfs in &mut config.virtual_file_systems {
        for m in &mut vfs.mounts {
            if m.real_path.is_file() && !m.real_is_file {
                m.real_is_file = true;
                changed = true;
            } else if m.real_path.is_dir() && m.real_is_file {
                m.real_is_file = false;
                changed = true;
            }
        }
    }
    if changed {
        let _ = config.save();
    }
    Ok(config)
}

/// 保存配置到文件
///
/// 将传入的配置序列化并写入配置文件
#[tauri::command]
pub fn save_config(config: Config) -> Result<(), String> {
    config.save().map_err(|e| e.to_string())
}

/// 启动共享服务
///
/// 根据当前配置启动 axum HTTP 服务，在后台运行
#[tauri::command]
pub async fn start_server() -> Result<String, String> {
    if SERVER_RUNNING.load(Ordering::SeqCst) {
        return Err("服务已在运行中".to_string());
    }

    let config = Config::load().map_err(|e| e.to_string())?;

    if config.virtual_file_systems.is_empty() {
        return Err("请先添加至少一个虚拟文件系统".to_string());
    }

    let addr = format!("{}:{}", config.server.host, config.server.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("绑定地址失败: {}", e))?;

    let app = sharing_server::create_router(config);

    // 在后台 spawn 服务任务
    tokio::spawn(async move {
        SERVER_RUNNING.store(true, Ordering::SeqCst);
        let _ = axum::serve(listener, app).await;
        SERVER_RUNNING.store(false, Ordering::SeqCst);
    });

    Ok(format!("http://{}", addr))
}

/// 停止共享服务
///
/// 当前实现：服务运行在 spawn 的任务中，无法直接 abort。
/// 可通过重启应用或后续引入 shutdown 机制实现。
#[tauri::command]
pub fn stop_server() -> Result<(), String> {
    if !SERVER_RUNNING.load(Ordering::SeqCst) {
        return Err("服务未在运行".to_string());
    }
    // 注意：当前 axum 服务在独立任务中运行，此处仅更新状态标记
    // 完整停止需要引入 axum 的 graceful shutdown 或通过进程管理实现
    SERVER_RUNNING.store(false, Ordering::SeqCst);
    Ok(())
}

/// 获取服务运行状态
///
/// 返回是否正在运行及当前配置的地址
#[tauri::command]
pub fn get_server_status() -> Result<serde_json::Value, String> {
    let config = Config::load().map_err(|e| e.to_string())?;
    let running = SERVER_RUNNING.load(Ordering::SeqCst);
    let addr = format!("{}:{}", config.server.host, config.server.port);

    Ok(serde_json::json!({
        "running": running,
        "address": format!("http://{}", addr),
        "port": config.server.port,
        "host": config.server.host,
    }))
}

/// 获取本机局域网 IP 地址
///
/// 用于在管理界面展示访问地址，便于用户在其他设备访问
#[tauri::command]
pub fn get_local_ip() -> Result<String, String> {
    local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .map_err(|e| format!("获取本机 IP 失败: {}", e))
}

/// 仅打开系统文件夹选择器（「挂载目录」入口）
///
/// 返回 `{ path, is_file: false }`，取消则 `null`。
#[tauri::command]
pub async fn open_mount_folder_dialog(
    app: tauri::AppHandle,
) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app
        .dialog()
        .file()
        .set_title("选择要挂载的文件夹")
        .blocking_pick_folder();
    Ok(folder.map(|p| {
        serde_json::json!({
            "path": p.to_string(),
            "is_file": false
        })
    }))
}

/// 仅打开系统文件选择器（「挂载文件」入口）
///
/// 返回 `{ path, is_file: true }`，取消则 `null`。
#[tauri::command]
pub async fn open_mount_file_dialog(
    app: tauri::AppHandle,
) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_dialog::DialogExt;
    let file = app
        .dialog()
        .file()
        .set_title("选择要挂载的文件")
        .blocking_pick_file();
    Ok(file.map(|p| {
        serde_json::json!({
            "path": p.to_string(),
            "is_file": true
        })
    }))
}

/// 清除目录打包下载的本地缓存
#[tauri::command]
pub fn clear_zip_cache() -> Result<(), String> {
    sharing_server::clear_zip_cache().map_err(|e| e.to_string())
}

/// 构建共享目录索引
///
/// 遍历所有启用的共享目录及目录型虚拟挂载，写入缓存目录。
/// 管理端在界面后台/最小化/托盘时（带防抖）调用。
#[tauri::command]
pub fn build_index() -> Result<(), String> {
    let config = Config::load().map_err(|e| e.to_string())?;
    sharing_server::build_index(&config).map_err(|e| e.to_string())
}
