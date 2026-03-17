//! sharing-manager - Tauri 2 主入口
//!
//! 系统托盘、管理窗口、命令注册与事件处理。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    Manager,
};
fn main() {
    tauri::Builder::default()
        // 注册 Shell 插件（用于打开链接等）
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        // 注册所有 Tauri 命令
        .invoke_handler(tauri::generate_handler![
            sharing_manager::get_config,
            sharing_manager::save_config,
            sharing_manager::start_server,
            sharing_manager::stop_server,
            sharing_manager::get_server_status,
            sharing_manager::get_local_ip,
            sharing_manager::open_folder_dialog,
            sharing_manager::open_file_dialog,
            sharing_manager::clear_zip_cache,
            sharing_manager::build_index,
        ])
        // 系统托盘与窗口逻辑
        .setup(|app| {
            // 创建托盘菜单：打开管理界面、退出
            let open_iid = MenuItem::with_id(app, "open", "打开管理界面", true, None::<&str>)?;
            let quit_iid = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_iid, &quit_iid])?;

            // 克隆 app handle 供托盘事件闭包使用
            let app_handle = app.handle().clone();

            // 构建系统托盘图标：双击打开管理窗口，菜单项处理打开/退出
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| {
                    match event.id.as_ref() {
                        "open" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(move |_tray, event| {
                    // 双击托盘图标时打开管理窗口
                    if let TrayIconEvent::DoubleClick { .. } = event {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("运行 sharing-manager 时出错");
}
