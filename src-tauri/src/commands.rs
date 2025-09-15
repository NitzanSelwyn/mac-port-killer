use crate::port_monitor::{get_active_ports_fallback, PortInfo, PortMonitor};
use crate::process_manager::{ProcessInfo, ProcessManager};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillResult {
    pub success: bool,
    pub message: String,
    pub pid: u32,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshResult {
    pub success: bool,
    pub ports: Vec<PortInfo>,
    pub timestamp: String,
}

pub struct AppState {
    pub port_monitor: Mutex<PortMonitor>,
    pub process_manager: Mutex<ProcessManager>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            port_monitor: Mutex::new(PortMonitor::new()),
            process_manager: Mutex::new(ProcessManager::new()),
        }
    }
}

#[tauri::command]
pub async fn get_ports(state: State<'_, AppState>) -> Result<Vec<PortInfo>, String> {
    let mut monitor = state
        .port_monitor
        .lock()
        .map_err(|e| format!("Failed to acquire port monitor lock: {}", e))?;

    match monitor.get_active_ports() {
        Ok(ports) => {
            log::info!("Successfully retrieved {} active ports", ports.len());
            Ok(ports)
        }
        Err(e) => {
            log::warn!("Failed to get ports using netstat2, trying fallback: {}", e);
            match get_active_ports_fallback() {
                Ok(ports) => {
                    log::info!("Successfully retrieved {} ports using fallback", ports.len());
                    Ok(ports)
                }
                Err(fallback_err) => {
                    let error_msg = format!(
                        "Failed to get ports. Primary: {}. Fallback: {}",
                        e, fallback_err
                    );
                    log::error!("{}", error_msg);
                    Err(error_msg)
                }
            }
        }
    }
}

#[tauri::command]
pub async fn kill_port(
    port: u16,
    force: bool,
    state: State<'_, AppState>,
) -> Result<KillResult, String> {
    let mut port_monitor = state
        .port_monitor
        .lock()
        .map_err(|e| format!("Failed to acquire port monitor lock: {}", e))?;

    let port_info = port_monitor
        .get_port_by_number(port)
        .map_err(|e| format!("Failed to find port {}: {}", port, e))?
        .ok_or_else(|| format!("No process found using port {}", port))?;

    if port_info.pid == 0 {
        return Ok(KillResult {
            success: false,
            message: format!("Cannot identify process for port {}", port),
            pid: 0,
            port,
        });
    }

    drop(port_monitor);

    let mut process_manager = state
        .process_manager
        .lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    match process_manager.kill_process_by_pid(port_info.pid, force) {
        Ok(true) => {
            log::info!(
                "Successfully killed process '{}' (PID: {}) on port {}",
                port_info.process_name,
                port_info.pid,
                port
            );
            Ok(KillResult {
                success: true,
                message: format!(
                    "Successfully terminated process '{}' (PID: {}) on port {}",
                    port_info.process_name, port_info.pid, port
                ),
                pid: port_info.pid,
                port,
            })
        }
        Ok(false) => Ok(KillResult {
            success: false,
            message: format!(
                "Failed to terminate process '{}' (PID: {}) on port {}",
                port_info.process_name, port_info.pid, port
            ),
            pid: port_info.pid,
            port,
        }),
        Err(e) => {
            log::error!(
                "Error killing process on port {}: {}",
                port,
                e
            );
            Ok(KillResult {
                success: false,
                message: format!("Error: {}", e),
                pid: port_info.pid,
                port,
            })
        }
    }
}

#[tauri::command]
pub async fn refresh_ports(state: State<'_, AppState>) -> Result<RefreshResult, String> {
    let ports = get_ports(state).await?;
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    Ok(RefreshResult {
        success: true,
        ports,
        timestamp,
    })
}

#[tauri::command]
pub async fn get_process_info(
    pid: u32,
    state: State<'_, AppState>,
) -> Result<ProcessInfo, String> {
    let mut manager = state
        .process_manager
        .lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    manager
        .get_process_info(pid)
        .map_err(|e| format!("Failed to get process info: {}", e))
}

#[tauri::command]
pub async fn get_protected_processes(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let manager = state
        .process_manager
        .lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    Ok(manager.get_protected_processes())
}

#[tauri::command]
pub async fn add_protected_process(
    process_name: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let mut manager = state
        .process_manager
        .lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    manager.add_protected_process(process_name.clone());
    log::info!("Added '{}' to protected processes", process_name);
    Ok(true)
}

#[tauri::command]
pub async fn remove_protected_process(
    process_name: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let mut manager = state
        .process_manager
        .lock()
        .map_err(|e| format!("Failed to acquire process manager lock: {}", e))?;

    let removed = manager.remove_protected_process(&process_name);
    if removed {
        log::info!("Removed '{}' from protected processes", process_name);
    }
    Ok(removed)
}

#[tauri::command]
pub async fn search_ports(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<PortInfo>, String> {
    let ports = get_ports(state).await?;
    let query_lower = query.to_lowercase();

    let filtered_ports: Vec<PortInfo> = ports
        .into_iter()
        .filter(|port| {
            port.process_name.to_lowercase().contains(&query_lower)
                || port.port.to_string().contains(&query)
                || port.protocol.to_lowercase().contains(&query_lower)
                || port.state.to_lowercase().contains(&query_lower)
        })
        .collect();

    Ok(filtered_ports)
}

#[tauri::command]
pub async fn get_settings() -> Result<crate::config::AppConfig, String> {
    crate::config::AppConfig::load()
        .map_err(|e| format!("Failed to load settings: {}", e))
}

#[tauri::command]
pub async fn save_settings(settings: crate::config::AppConfig) -> Result<bool, String> {
    settings.save()
        .map(|_| true)
        .map_err(|e| format!("Failed to save settings: {}", e))
}

#[tauri::command]
pub async fn reset_settings() -> Result<crate::config::AppConfig, String> {
    let default_settings = crate::config::AppConfig::default();
    default_settings.save()
        .map(|_| default_settings)
        .map_err(|e| format!("Failed to reset settings: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kill_result_creation() {
        let result = KillResult {
            success: true,
            message: "Test message".to_string(),
            pid: 1234,
            port: 8080,
        };

        assert!(result.success);
        assert_eq!(result.message, "Test message");
        assert_eq!(result.pid, 1234);
        assert_eq!(result.port, 8080);
    }

    #[test]
    fn test_refresh_result_creation() {
        let result = RefreshResult {
            success: true,
            ports: vec![],
            timestamp: "2025-01-01 12:00:00".to_string(),
        };

        assert!(result.success);
        assert!(result.ports.is_empty());
        assert_eq!(result.timestamp, "2025-01-01 12:00:00");
    }

    #[test]
    fn test_app_state_creation() {
        let state = AppState::new();
        assert!(state.port_monitor.lock().is_ok());
        assert!(state.process_manager.lock().is_ok());
    }
}