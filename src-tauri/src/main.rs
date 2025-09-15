#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod audit;
mod commands;
mod config;
mod port_monitor;
mod process_manager;
mod tray;
mod validation;

use commands::AppState;
use tauri::Manager;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            log::info!("Starting Mac Port Killer v{}", env!("CARGO_PKG_VERSION"));

            // Initialize app state
            let app_state = AppState::new();
            app.manage(app_state);

            // For now, skip the tray initialization to focus on getting the window working
            // TODO: Fix tray icon loading issue
            
            // Show the main window on startup for testing
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.center();
                let _ = window.set_focus();
                let _ = window.set_always_on_top(true);
                let _ = window.unminimize();
            }

            log::info!("Mac Port Killer initialized successfully");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_ports,
            commands::kill_port,
            commands::refresh_ports,
            commands::get_process_info,
            commands::get_protected_processes,
            commands::add_protected_process,
            commands::remove_protected_process,
            commands::search_ports,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
        ])
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                // Hide window instead of closing when user clicks close
                window.hide().unwrap();
                api.prevent_close();
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

