#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod commands;
mod config;
mod port_monitor;
mod process_manager;
mod tray;

use commands::AppState;
use std::sync::Arc;
use tray::SystemTray;

fn main() {
    env_logger::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            log::info!("Starting Mac Port Killer v{}", env!("CARGO_PKG_VERSION"));

            // Initialize app state
            let app_state = AppState::new();
            app.manage(app_state);

            // Initialize system tray with Arc for thread-safe sharing
            let system_tray = Arc::new(SystemTray::new());
            if let Err(e) = system_tray.init(app) {
                log::error!("Failed to initialize system tray: {}", e);
            }
            app.manage(system_tray);

            // Hide the main window on startup (we're a tray app)
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }

            // Set up global keyboard shortcuts
            setup_global_shortcuts(app)?;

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

fn setup_global_shortcuts(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::Manager;
    
    // Register global shortcuts
    let app_handle = app.handle();
    
    // Cmd+Shift+P - Show/Hide window
    app_handle.global_shortcut().register("CmdOrCtrl+Shift+P", move || {
        if let Some(window) = app_handle.get_webview_window("main") {
            if window.is_visible().unwrap_or(false) {
                let _ = window.hide();
            } else {
                let _ = window.show();
                let _ = window.set_focus();
                let _ = window.center();
            }
        }
    })?;

    Ok(())
}