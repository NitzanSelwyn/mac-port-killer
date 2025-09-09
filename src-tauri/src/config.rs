use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::api::path::config_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub refresh_interval: u64,  // seconds
    pub start_at_login: bool,
    pub show_notifications: bool,
    pub protected_processes: Vec<String>,
    pub theme: Theme,
    pub auto_hide_window: bool,
    pub show_port_count_in_tray: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    System,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            refresh_interval: 5,
            start_at_login: false,
            show_notifications: true,
            protected_processes: vec![
                "kernel_task".to_string(),
                "launchd".to_string(),
                "WindowServer".to_string(),
                "loginwindow".to_string(),
                "SystemUIServer".to_string(),
                "Dock".to_string(),
                "Finder".to_string(),
                "ssh".to_string(),
                "sshd".to_string(),
            ],
            theme: Theme::Dark,
            auto_hide_window: true,
            show_port_count_in_tray: true,
        }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let config_path = Self::get_config_path()?;
        
        if config_path.exists() {
            let contents = fs::read_to_string(&config_path)?;
            let config: AppConfig = serde_json::from_str(&contents)?;
            Ok(config)
        } else {
            let config = AppConfig::default();
            config.save()?;
            Ok(config)
        }
    }

    pub fn save(&self) -> Result<()> {
        let config_path = Self::get_config_path()?;
        
        // Ensure the directory exists
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        
        let contents = serde_json::to_string_pretty(self)?;
        fs::write(&config_path, contents)?;
        
        Ok(())
    }

    fn get_config_path() -> Result<PathBuf> {
        let mut path = config_dir()
            .ok_or_else(|| anyhow::anyhow!("Failed to find config directory"))?;
        path.push("com.macportkiller.app");
        path.push("config.json");
        Ok(path)
    }

    pub fn add_protected_process(&mut self, process_name: String) {
        if !self.protected_processes.contains(&process_name) {
            self.protected_processes.push(process_name);
        }
    }

    pub fn remove_protected_process(&mut self, process_name: &str) -> bool {
        if let Some(pos) = self.protected_processes.iter().position(|p| p == process_name) {
            self.protected_processes.remove(pos);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AppConfig::default();
        assert_eq!(config.refresh_interval, 5);
        assert!(!config.start_at_login);
        assert!(config.show_notifications);
        assert!(!config.protected_processes.is_empty());
    }

    #[test]
    fn test_add_remove_protected_process() {
        let mut config = AppConfig::default();
        
        config.add_protected_process("test_process".to_string());
        assert!(config.protected_processes.contains(&"test_process".to_string()));
        
        assert!(config.remove_protected_process("test_process"));
        assert!(!config.protected_processes.contains(&"test_process".to_string()));
        
        assert!(!config.remove_protected_process("non_existent"));
    }
}