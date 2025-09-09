use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use sysinfo::{Pid, Process, ProcessExt, Signal, System, SystemExt};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub is_protected: bool,
}

pub struct ProcessManager {
    system: System,
    protected_processes: HashSet<String>,
}

impl ProcessManager {
    pub fn new() -> Self {
        let mut protected_processes = HashSet::new();
        
        // Critical system processes that should never be killed
        let protected = vec![
            "kernel_task",
            "launchd",
            "SystemUIServer",
            "WindowServer",
            "loginwindow",
            "ssh",
            "sshd",
            "mds",
            "mds_stores",
            "mdworker",
            "mdworker_shared",
            "com.apple.dock.extra",
            "Dock",
            "Finder",
            "cfprefsd",
            "coreservicesd",
            "coreauthd",
            "securityd",
            "trustd",
            "distnoted",
            "configd",
            "powerd",
            "logd",
            "syslogd",
            "UserEventAgent",
            "systemstats",
            "thermald",
            "hidd",
            "bluetoothd",
            "AirPlayUIAgent",
            "WiFiAgent",
        ];

        for process in protected {
            protected_processes.insert(process.to_string());
        }

        Self {
            system: System::new_all(),
            protected_processes,
        }
    }

    pub fn refresh_system(&mut self) {
        self.system.refresh_all();
    }

    pub fn is_process_protected(&self, process_name: &str) -> bool {
        self.protected_processes.contains(process_name)
    }

    pub fn add_protected_process(&mut self, process_name: String) {
        self.protected_processes.insert(process_name);
    }

    pub fn remove_protected_process(&mut self, process_name: &str) -> bool {
        self.protected_processes.remove(process_name)
    }

    pub fn get_protected_processes(&self) -> Vec<String> {
        let mut processes: Vec<String> = self.protected_processes.iter().cloned().collect();
        processes.sort();
        processes
    }

    pub fn validate_process_exists(&mut self, pid: u32) -> Result<ProcessInfo> {
        self.refresh_system();
        
        let pid_obj = Pid::from(pid as usize);
        if let Some(process) = self.system.process(pid_obj) {
            let name = process.name().to_string();
            let is_protected = self.is_process_protected(&name);
            
            Ok(ProcessInfo {
                pid,
                name,
                is_protected,
            })
        } else {
            anyhow::bail!("Process with PID {} not found", pid)
        }
    }

    pub fn kill_process_by_pid(&mut self, pid: u32, force: bool) -> Result<bool> {
        self.refresh_system();
        
        let process_info = self.validate_process_exists(pid)
            .context(format!("Failed to validate process with PID {}", pid))?;

        if process_info.is_protected && !force {
            anyhow::bail!(
                "Process '{}' (PID: {}) is protected. Use force option to override.",
                process_info.name,
                pid
            );
        }

        let pid_obj = Pid::from(pid as usize);
        if let Some(process) = self.system.process(pid_obj) {
            let signal = if force {
                Signal::Kill
            } else {
                Signal::Term
            };

            match process.kill_with(signal) {
                Some(true) => {
                    log::info!(
                        "Successfully sent {} signal to process '{}' (PID: {})",
                        if force { "SIGKILL" } else { "SIGTERM" },
                        process_info.name,
                        pid
                    );
                    Ok(true)
                }
                Some(false) => {
                    anyhow::bail!(
                        "Failed to kill process '{}' (PID: {}). Permission denied or process already terminated.",
                        process_info.name,
                        pid
                    );
                }
                None => {
                    anyhow::bail!(
                        "Kill operation not supported for process '{}' (PID: {}) on this platform",
                        process_info.name,
                        pid
                    );
                }
            }
        } else {
            anyhow::bail!("Process with PID {} no longer exists", pid);
        }
    }

    pub fn kill_processes_by_name(&mut self, name: &str, force: bool) -> Result<Vec<u32>> {
        self.refresh_system();
        
        if self.is_process_protected(name) && !force {
            anyhow::bail!("Process '{}' is protected. Use force option to override.", name);
        }

        let mut killed_pids = Vec::new();
        let processes: Vec<_> = self
            .system
            .processes()
            .iter()
            .filter(|(_, process)| process.name() == name)
            .map(|(&pid, _)| pid)
            .collect();

        if processes.is_empty() {
            anyhow::bail!("No processes found with name '{}'", name);
        }

        for pid in processes {
            let pid_u32 = pid.as_u32();
            match self.kill_process_by_pid(pid_u32, force) {
                Ok(true) => killed_pids.push(pid_u32),
                Err(e) => log::warn!("Failed to kill process {} (PID: {}): {}", name, pid_u32, e),
            }
        }

        Ok(killed_pids)
    }

    pub fn get_process_info(&mut self, pid: u32) -> Result<ProcessInfo> {
        self.validate_process_exists(pid)
    }

    pub fn get_all_processes(&mut self) -> Vec<ProcessInfo> {
        self.refresh_system();
        
        self.system
            .processes()
            .iter()
            .map(|(&pid, process)| {
                let name = process.name().to_string();
                ProcessInfo {
                    pid: pid.as_u32(),
                    name: name.clone(),
                    is_protected: self.is_process_protected(&name),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_manager_creation() {
        let manager = ProcessManager::new();
        assert!(!manager.protected_processes.is_empty());
    }

    #[test]
    fn test_protected_process_check() {
        let manager = ProcessManager::new();
        assert!(manager.is_process_protected("kernel_task"));
        assert!(manager.is_process_protected("Finder"));
        assert!(!manager.is_process_protected("some_random_process"));
    }

    #[test]
    fn test_add_remove_protected_process() {
        let mut manager = ProcessManager::new();
        
        manager.add_protected_process("test_process".to_string());
        assert!(manager.is_process_protected("test_process"));
        
        assert!(manager.remove_protected_process("test_process"));
        assert!(!manager.is_process_protected("test_process"));
        
        assert!(!manager.remove_protected_process("non_existent"));
    }

    #[test]
    fn test_process_info_creation() {
        let info = ProcessInfo {
            pid: 1234,
            name: "test".to_string(),
            is_protected: false,
        };
        
        assert_eq!(info.pid, 1234);
        assert_eq!(info.name, "test");
        assert!(!info.is_protected);
    }
}