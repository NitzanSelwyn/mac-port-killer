use crate::commands::{AppState, get_ports, kill_port};
use crate::port_monitor::PortInfo;
use anyhow::Result;
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuBuilder, MenuEvent, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, State, Wry,
};
use tauri::async_runtime::spawn;
use tokio::time::{sleep, Duration};

pub struct SystemTray {
    tray_icon: Arc<Mutex<Option<TrayIcon>>>,
    current_ports: Arc<Mutex<Vec<PortInfo>>>,
}

impl SystemTray {
    pub fn new() -> Self {
        Self {
            tray_icon: Arc::new(Mutex::new(None)),
            current_ports: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn init(&self, app: &App) -> Result<()> {
        let tray_icon = self.create_tray_icon(app)?;
        *self.tray_icon.lock().unwrap() = Some(tray_icon);
        self.setup_event_handlers(app);
        self.start_auto_refresh(app.handle().clone());
        Ok(())
    }

    fn create_tray_icon(&self, app: &App) -> Result<TrayIcon> {
        let menu = self.create_initial_menu(app)?;
        
        // Create a simple default icon
        let tray = TrayIconBuilder::new()
            .menu(&menu)
            .tooltip("Mac Port Killer - Monitor network ports")
            .show_menu_on_left_click(true)
            .build(app)?;

        Ok(tray)
    }

    fn create_initial_menu(&self, app: &App) -> Result<Menu<Wry>> {
        let loading = MenuItem::with_id(app, "loading", "Loading ports...", false, None::<&str>)?;
        let refresh = MenuItem::with_id(app, "refresh", "Refresh Ports", true, Some("Cmd+R"))?;
        let show_window = MenuItem::with_id(app, "show_window", "Show Window", true, Some("Cmd+O"))?;
        let settings = MenuItem::with_id(app, "settings", "Settings...", true, Some("Cmd+,"))?;
        let about = MenuItem::with_id(app, "about", "About Mac Port Killer", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Quit", true, Some("Cmd+Q"))?;

        let menu = MenuBuilder::new(app)
            .item(&loading)
            .separator()
            .item(&refresh)
            .item(&show_window)
            .separator()
            .item(&settings)
            .item(&about)
            .separator()
            .item(&quit)
            .build()?;

        Ok(menu)
    }

    pub fn update_menu_with_ports(&self, app: &AppHandle, ports: Vec<PortInfo>) -> Result<()> {
        let mut menu_builder = MenuBuilder::new(app);

        // Add port counts header
        let header = MenuItem::with_id(
            app,
            "header",
            &format!("Active Ports ({})", ports.len()),
            false,
            None::<&str>,
        )?;
        menu_builder = menu_builder.item(&header);
        menu_builder = menu_builder.separator();

        // Group ports by state for better organization
        let listening_ports: Vec<_> = ports.iter()
            .filter(|p| p.state == "LISTEN")
            .cloned()
            .collect();
        
        let established_ports: Vec<_> = ports.iter()
            .filter(|p| p.state == "ESTABLISHED")
            .cloned()
            .collect();

        // Add listening ports section
        if !listening_ports.is_empty() {
            let section_header = MenuItem::with_id(
                app,
                "listening_header",
                &format!("--- LISTENING ({}) ---", listening_ports.len()),
                false,
                None::<&str>,
            )?;
            menu_builder = menu_builder.item(&section_header);

            for (index, port) in listening_ports.iter().take(10).enumerate() {
                let port_label = format!(
                    ":{} - {} (PID: {})",
                    port.port,
                    port.process_name,
                    port.pid
                );

                let item_id = format!("port_{}_{}", port.port, index);
                let menu_item = MenuItem::with_id(
                    app,
                    &item_id,
                    &port_label,
                    !self.is_protected(&port.process_name),
                    None::<&str>,
                )?;
                menu_builder = menu_builder.item(&menu_item);
            }
            
            if listening_ports.len() > 10 {
                let more_item = MenuItem::with_id(
                    app,
                    "listening_more",
                    &format!("... and {} more", listening_ports.len() - 10),
                    false,
                    None::<&str>,
                )?;
                menu_builder = menu_builder.item(&more_item);
            }
        }

        // Add established connections section
        if !established_ports.is_empty() {
            if !listening_ports.is_empty() {
                menu_builder = menu_builder.separator();
            }
            
            let section_header = MenuItem::with_id(
                app,
                "established_header",
                &format!("--- ESTABLISHED ({}) ---", established_ports.len()),
                false,
                None::<&str>,
            )?;
            menu_builder = menu_builder.item(&section_header);

            for (index, port) in established_ports.iter().take(5).enumerate() {
                let port_label = format!(
                    ":{} - {} (PID: {})",
                    port.port,
                    port.process_name,
                    port.pid
                );

                let item_id = format!("port_{}_{}", port.port, 100 + index);
                let menu_item = MenuItem::with_id(
                    app,
                    &item_id,
                    &port_label,
                    !self.is_protected(&port.process_name),
                    None::<&str>,
                )?;
                menu_builder = menu_builder.item(&menu_item);
            }
            
            if established_ports.len() > 5 {
                let more_item = MenuItem::with_id(
                    app,
                    "established_more",
                    &format!("... and {} more", established_ports.len() - 5),
                    false,
                    None::<&str>,
                )?;
                menu_builder = menu_builder.item(&more_item);
            }
        }

        // Add static menu items
        menu_builder = menu_builder.separator();
        
        let refresh = MenuItem::with_id(app, "refresh", "Refresh Ports", true, Some("Cmd+R"))?;
        let show_window = MenuItem::with_id(app, "show_window", "Show Window", true, Some("Cmd+O"))?;
        let settings = MenuItem::with_id(app, "settings", "Settings...", true, Some("Cmd+,"))?;
        let about = MenuItem::with_id(app, "about", "About Mac Port Killer", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Quit", true, Some("Cmd+Q"))?;

        let menu = menu_builder
            .item(&refresh)
            .item(&show_window)
            .separator()
            .item(&settings)
            .item(&about)
            .separator()
            .item(&quit)
            .build()?;

        // Update the tray menu
        if let Ok(tray_guard) = self.tray_icon.lock() {
            if let Some(tray) = tray_guard.as_ref() {
                tray.set_menu(Some(menu))?;
            }
        }

        // Update stored ports
        *self.current_ports.lock().unwrap() = ports;

        Ok(())
    }


    fn is_protected(&self, process_name: &str) -> bool {
        const PROTECTED: &[&str] = &[
            "kernel_task", "launchd", "WindowServer", "loginwindow",
            "SystemUIServer", "Dock", "Finder", "ssh", "sshd"
        ];
        PROTECTED.contains(&process_name)
    }

    fn setup_event_handlers(&self, app: &App) {
        let _app_handle = app.handle().clone();
        
        app.on_menu_event(move |app, event| {
            handle_menu_event(app, event);
        });

        app.on_tray_icon_event(move |app, event| {
            handle_tray_event(app, event);
        });
    }

    fn start_auto_refresh(&self, app_handle: AppHandle) {
        let tray = self.clone();
        
        spawn(async move {
            loop {
                sleep(Duration::from_secs(5)).await;
                
                if let Some(state) = app_handle.try_state::<AppState>() {
                    match get_ports(State::from(state)).await {
                        Ok(ports) => {
                            if let Err(e) = tray.update_menu_with_ports(&app_handle, ports) {
                                log::error!("Failed to update tray menu: {}", e);
                            }
                        }
                        Err(e) => {
                            log::error!("Failed to get ports for tray update: {}", e);
                        }
                    }
                }
            }
        });
    }
}

impl Clone for SystemTray {
    fn clone(&self) -> Self {
        Self {
            tray_icon: Arc::clone(&self.tray_icon),
            current_ports: Arc::clone(&self.current_ports),
        }
    }
}

fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    
    match id {
        "quit" => {
            log::info!("Quit menu item clicked");
            app.exit(0);
        }
        "refresh" => {
            log::info!("Refresh menu item clicked");
            refresh_ports_in_tray(app);
        }
        "show_window" => {
            log::info!("Show window menu item clicked");
            show_main_window(app);
        }
        "settings" => {
            log::info!("Settings menu item clicked");
            show_settings_window(app);
        }
        "about" => {
            log::info!("About menu item clicked");
            show_about_dialog(app);
        }
        id => {
            // Check if it's a port menu item (format: port_portnumber_index)
            if id.starts_with("port_") {
                let parts: Vec<&str> = id.split('_').collect();
                if parts.len() >= 3 {
                    if let Ok(port) = parts[1].parse::<u16>() {
                        log::info!("Port {} menu item clicked", port);
                        kill_port_from_tray(app, port);
                    }
                }
            }
        }
    }
}

fn handle_tray_event(app: &AppHandle, event: TrayIconEvent) {
    match event {
        TrayIconEvent::Click {
            button,
            button_state,
            ..
        } => {
            if button == MouseButton::Left && button_state == MouseButtonState::Up {
                log::info!("Tray icon left clicked");
                // In Tauri 2.x, we can't manually show the menu, so we'll set it to show on left click
                // and refresh the ports when clicked
                refresh_ports_in_tray(app);
            } else if button == MouseButton::Right && button_state == MouseButtonState::Up {
                log::debug!("Tray icon right clicked - menu will show");
            }
        }
        TrayIconEvent::DoubleClick { button, .. } => {
            if button == MouseButton::Left {
                log::info!("Tray icon double clicked");
                show_main_window(app);
            }
        }
        _ => {}
    }
}

fn refresh_ports_in_tray(app: &AppHandle) {
    let app_handle = app.clone();
    
    spawn(async move {
        if let Some(state) = app_handle.try_state::<AppState>() {
            match get_ports(State::from(state)).await {
                Ok(ports) => {
                    log::info!("Refreshed ports from tray: found {} ports", ports.len());
                    
                    if let Some(tray) = app_handle.try_state::<Arc<SystemTray>>() {
                        if let Err(e) = tray.update_menu_with_ports(&app_handle, ports) {
                            log::error!("Failed to update tray menu: {}", e);
                        }
                    }
                }
                Err(e) => {
                    log::error!("Failed to refresh ports from tray: {}", e);
                }
            }
        }
    });
}

fn kill_port_from_tray(app: &AppHandle, port: u16) {
    let app_handle = app.clone();
    
    spawn(async move {
        if let Some(state) = app_handle.try_state::<AppState>() {
            match kill_port(port, false, State::from(state)).await {
                Ok(result) => {
                    log::info!("Kill port {} result: {:?}", port, result);
                    
                    // Refresh ports after kill
                    if result.success {
                        sleep(Duration::from_millis(500)).await;
                        refresh_ports_in_tray(&app_handle);
                    }
                }
                Err(e) => {
                    log::error!("Failed to kill port {} from tray: {}", port, e);
                }
            }
        }
    });
}

fn show_main_window(app: &AppHandle) {
    log::info!("Attempting to show main window");
    if let Some(window) = app.get_webview_window("main") {
        log::info!("Found main window, showing it");
        if let Err(e) = window.show() {
            log::error!("Failed to show window: {}", e);
        }
        if let Err(e) = window.set_focus() {
            log::error!("Failed to set focus: {}", e);
        }
        if let Err(e) = window.center() {
            log::error!("Failed to center window: {}", e);
        }
        log::info!("Window should now be visible");
    } else {
        log::error!("Main window not found!");
    }
}

fn show_settings_window(app: &AppHandle) {
    use tauri::webview::WebviewWindowBuilder;
    
    // Check if settings window already exists
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    
    // Create new settings window
    let _window = WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App("settings.html".into()))
        .title("Settings")
        .inner_size(600.0, 700.0)
        .resizable(true)
        .minimizable(true)
        .center()
        .build()
        .expect("Failed to create settings window");
}

fn show_about_dialog(app: &AppHandle) {
    use tauri::webview::WebviewWindowBuilder;
    
    // Check if about window already exists
    if let Some(window) = app.get_webview_window("about") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    
    // Create new about window
    let _window = WebviewWindowBuilder::new(app, "about", tauri::WebviewUrl::App("about.html".into()))
        .title("About Mac Port Killer")
        .inner_size(500.0, 600.0)
        .resizable(false)
        .minimizable(false)
        .center()
        .build()
        .expect("Failed to create about window");
}