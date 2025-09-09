use crate::commands::{AppState, get_ports, kill_port};
use crate::port_monitor::PortInfo;
use anyhow::Result;
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuBuilder, MenuEvent, MenuItem, PredefinedMenuItem, Submenu, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, Runtime, State, Wry,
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
        self.start_auto_refresh(app.handle());
        Ok(())
    }

    fn create_tray_icon(&self, app: &App) -> Result<TrayIcon> {
        let menu = self.create_initial_menu(app)?;
        
        let tray = TrayIconBuilder::new()
            .icon(app.default_window_icon().unwrap().clone())
            .menu(Some(menu))
            .tooltip("Mac Port Killer - Monitor network ports")
            .menu_on_left_click(false)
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

        // Group ports by state for better organization
        let listening_ports: Vec<_> = ports.iter()
            .filter(|p| p.state == "LISTEN")
            .cloned()
            .collect();
        
        let established_ports: Vec<_> = ports.iter()
            .filter(|p| p.state == "ESTABLISHED")
            .cloned()
            .collect();
        
        let other_ports: Vec<_> = ports.iter()
            .filter(|p| p.state != "LISTEN" && p.state != "ESTABLISHED")
            .cloned()
            .collect();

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

        // Add listening ports
        if !listening_ports.is_empty() {
            let listening_items = self.create_port_menu_items(app, &listening_ports, "LISTENING")?;
            let listening_submenu = Submenu::with_id_and_items(
                app,
                "listening",
                &format!("Listening ({})", listening_ports.len()),
                true,
                &listening_items,
            )?;
            menu_builder = menu_builder.item(&listening_submenu);
        }

        // Add established connections
        if !established_ports.is_empty() {
            let established_items = self.create_port_menu_items(app, &established_ports, "ESTABLISHED")?;
            let established_submenu = Submenu::with_id_and_items(
                app,
                "established",
                &format!("Established ({})", established_ports.len()),
                true,
                &established_items,
            )?;
            menu_builder = menu_builder.item(&established_submenu);
        }

        // Add other ports
        if !other_ports.is_empty() {
            let other_items = self.create_port_menu_items(app, &other_ports, "OTHER")?;
            let other_submenu = Submenu::with_id_and_items(
                app,
                "other",
                &format!("Other ({})", other_ports.len()),
                true,
                &other_items,
            )?;
            menu_builder = menu_builder.item(&other_submenu);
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

    fn create_port_menu_items(
        &self,
        app: &AppHandle,
        ports: &[PortInfo],
        category: &str,
    ) -> Result<Vec<MenuItemBuilder<Wry>>> {
        let mut items = Vec::new();

        for (index, port) in ports.iter().take(15).enumerate() {
            // Create port info submenu
            let port_label = format!(
                "{}: {} (PID: {})",
                port.port,
                port.process_name,
                port.pid
            );

            let item_id = format!("{}_{}_{}_{}", category.to_lowercase(), port.protocol.to_lowercase(), port.port, index);
            
            // Create submenu items for each port
            let mut port_items = Vec::new();
            
            // Port details
            let details = MenuItem::with_id(
                app,
                &format!("{}_details", item_id),
                &format!("Protocol: {} | State: {}", port.protocol, port.state),
                false,
                None::<&str>,
            )?;
            port_items.push(details);
            
            // Kill action (if not protected)
            let kill_id = format!("kill_{}", port.port);
            let kill_label = if self.is_protected(&port.process_name) {
                "Protected Process"
            } else {
                "Kill Process"
            };
            let kill_item = MenuItem::with_id(
                app,
                &kill_id,
                kill_label,
                !self.is_protected(&port.process_name),
                None::<&str>,
            )?;
            port_items.push(kill_item);

            // Create submenu for the port
            let port_submenu = Submenu::with_id_and_items(
                app,
                &item_id,
                &port_label,
                true,
                &port_items,
            )?;
            
            items.push(MenuItemBuilder::from(port_submenu));
        }

        if ports.len() > 15 {
            let more_item = MenuItem::with_id(
                app,
                &format!("{}_more", category.to_lowercase()),
                &format!("... and {} more", ports.len() - 15),
                false,
                None::<&str>,
            )?;
            items.push(MenuItemBuilder::from(more_item));
        }

        Ok(items)
    }

    fn is_protected(&self, process_name: &str) -> bool {
        const PROTECTED: &[&str] = &[
            "kernel_task", "launchd", "WindowServer", "loginwindow",
            "SystemUIServer", "Dock", "Finder", "ssh", "sshd"
        ];
        PROTECTED.contains(&process_name)
    }

    fn setup_event_handlers(&self, app: &App) {
        let app_handle = app.handle().clone();
        
        app.on_menu_event(move |app, event| {
            handle_menu_event(app, event);
        });

        let app_handle = app.handle().clone();
        app.on_tray_icon_event(move |tray, event| {
            handle_tray_event(&app_handle, tray, event);
        });
    }

    fn start_auto_refresh(&self, app_handle: AppHandle) {
        let tray = self.clone();
        
        spawn(async move {
            loop {
                sleep(Duration::from_secs(5)).await;
                
                if let Ok(state) = app_handle.try_state::<AppState>() {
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
        id if id.starts_with("kill_") => {
            if let Ok(port) = id.strip_prefix("kill_").unwrap().parse::<u16>() {
                log::info!("Kill port {} menu item clicked", port);
                kill_port_from_tray(app, port);
            }
        }
        _ => {
            log::debug!("Unknown menu item clicked: {}", id);
        }
    }
}

fn handle_tray_event(app: &AppHandle, _tray: &TrayIcon, event: TrayIconEvent) {
    match event {
        TrayIconEvent::Click {
            button,
            button_state,
            ..
        } => {
            if button == MouseButton::Left && button_state == MouseButtonState::Up {
                log::info!("Tray icon left clicked");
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
        if let Ok(state) = app_handle.try_state::<AppState>() {
            match get_ports(State::from(state)).await {
                Ok(ports) => {
                    log::info!("Refreshed ports from tray: found {} ports", ports.len());
                    
                    if let Ok(tray) = app_handle.try_state::<Arc<SystemTray>>() {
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
        if let Ok(state) = app_handle.try_state::<AppState>() {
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
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.center();
    }
}

fn show_settings_window(_app: &AppHandle) {
    // TODO: Implement settings window
    log::info!("Settings window not yet implemented");
}

fn show_about_dialog(_app: &AppHandle) {
    // TODO: Implement about dialog
    log::info!("About dialog not yet implemented");
}