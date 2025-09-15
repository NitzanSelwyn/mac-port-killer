use anyhow::Result;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp: DateTime<Local>,
    pub action: AuditAction,
    pub success: bool,
    pub details: String,
    pub user_info: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditAction {
    KillProcess {
        port: u16,
        pid: u32,
        process_name: String,
        force: bool,
    },
    SettingsChanged {
        setting: String,
        old_value: String,
        new_value: String,
    },
    ProtectedProcessModified {
        action: String,
        process_name: String,
    },
    ApplicationStarted,
    ApplicationStopped,
}

pub struct AuditLogger {
    log_path: PathBuf,
    max_entries: usize,
}

impl AuditLogger {
    pub fn new(_app_handle: &tauri::AppHandle) -> Result<Self> {
        let mut log_path = dirs::data_dir()
            .ok_or_else(|| anyhow::anyhow!("Failed to get data directory"))?;
        log_path.push("com.macportkiller.app");
        log_path.push("logs");
        log_path.push("audit.log");

        // Ensure directory exists
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent)?;
        }

        Ok(Self {
            log_path,
            max_entries: 10000,
        })
    }

    pub fn log(&self, action: AuditAction, success: bool, details: String) -> Result<()> {
        let entry = AuditEntry {
            timestamp: Local::now(),
            action,
            success,
            details,
            user_info: Self::get_user_info(),
        };

        self.write_entry(&entry)?;
        self.rotate_if_needed()?;

        Ok(())
    }

    fn write_entry(&self, entry: &AuditEntry) -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)?;

        let json = serde_json::to_string(entry)?;
        writeln!(file, "{}", json)?;

        Ok(())
    }

    fn rotate_if_needed(&self) -> Result<()> {
        let content = fs::read_to_string(&self.log_path)?;
        let lines: Vec<&str> = content.lines().collect();

        if lines.len() > self.max_entries {
            // Keep only the last max_entries entries
            let start = lines.len().saturating_sub(self.max_entries);
            let kept_entries = lines[start..].join("\n");
            fs::write(&self.log_path, kept_entries + "\n")?;

            // Archive old entries
            let archive_path = self.log_path.with_extension("log.old");
            let archived_entries = lines[..start].join("\n");
            fs::write(archive_path, archived_entries + "\n")?;
        }

        Ok(())
    }

    pub fn get_recent_entries(&self, count: usize) -> Result<Vec<AuditEntry>> {
        if !self.log_path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&self.log_path)?;
        let lines: Vec<&str> = content.lines().collect();

        let start = lines.len().saturating_sub(count);
        let mut entries = Vec::new();

        for line in &lines[start..] {
            if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
                entries.push(entry);
            }
        }

        Ok(entries)
    }

    pub fn search_entries(&self, filter: AuditFilter) -> Result<Vec<AuditEntry>> {
        if !self.log_path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&self.log_path)?;
        let mut entries = Vec::new();

        for line in content.lines() {
            if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
                if filter.matches(&entry) {
                    entries.push(entry);
                }
            }
        }

        Ok(entries)
    }

    fn get_user_info() -> Option<String> {
        std::env::var("USER").ok()
    }
}

#[derive(Debug, Clone)]
pub struct AuditFilter {
    pub action_type: Option<String>,
    pub success_only: Option<bool>,
    pub from_date: Option<DateTime<Local>>,
    pub to_date: Option<DateTime<Local>>,
}

impl AuditFilter {
    pub fn matches(&self, entry: &AuditEntry) -> bool {
        if let Some(success_only) = self.success_only {
            if entry.success != success_only {
                return false;
            }
        }

        if let Some(from) = &self.from_date {
            if entry.timestamp < *from {
                return false;
            }
        }

        if let Some(to) = &self.to_date {
            if entry.timestamp > *to {
                return false;
            }
        }

        // Add more filter conditions as needed

        true
    }
}

// Rate limiting for kill operations
pub struct RateLimiter {
    max_operations: usize,
    window_seconds: u64,
    operations: Vec<DateTime<Local>>,
}

impl RateLimiter {
    pub fn new(max_operations: usize, window_seconds: u64) -> Self {
        Self {
            max_operations,
            window_seconds,
            operations: Vec::new(),
        }
    }

    pub fn check_and_add(&mut self) -> Result<()> {
        let now = Local::now();
        let window_start = now - chrono::Duration::seconds(self.window_seconds as i64);

        // Remove old operations outside the window
        self.operations.retain(|&op| op > window_start);

        // Check if we've hit the limit
        if self.operations.len() >= self.max_operations {
            anyhow::bail!(
                "Rate limit exceeded: Maximum {} operations per {} seconds",
                self.max_operations,
                self.window_seconds
            );
        }

        // Add the new operation
        self.operations.push(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter() {
        let mut limiter = RateLimiter::new(3, 60);

        // Should allow first 3 operations
        assert!(limiter.check_and_add().is_ok());
        assert!(limiter.check_and_add().is_ok());
        assert!(limiter.check_and_add().is_ok());

        // 4th operation should fail
        assert!(limiter.check_and_add().is_err());
    }
}