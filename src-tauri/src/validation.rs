use anyhow::{bail, Result};
use regex::Regex;

pub struct Validator;

impl Validator {
    /// Validate port number is within valid range
    pub fn validate_port(port: u16) -> Result<()> {
        if port == 0 {
            bail!("Port number cannot be 0");
        }
        // Port numbers 1-1023 are privileged ports
        if port < 1024 {
            log::warn!("Attempting to manage privileged port: {}", port);
        }
        Ok(())
    }

    /// Validate PID is reasonable
    pub fn validate_pid(pid: u32) -> Result<()> {
        if pid == 0 {
            bail!("PID cannot be 0");
        }
        if pid == 1 {
            bail!("Cannot kill init process (PID 1)");
        }
        Ok(())
    }

    /// Validate process name doesn't contain dangerous characters
    pub fn validate_process_name(name: &str) -> Result<()> {
        if name.is_empty() {
            bail!("Process name cannot be empty");
        }
        
        if name.len() > 256 {
            bail!("Process name too long");
        }

        // Only allow alphanumeric, dots, dashes, underscores, and spaces
        let valid_name = Regex::new(r"^[a-zA-Z0-9\.\-_\s]+$")?;
        if !valid_name.is_match(name) {
            bail!("Process name contains invalid characters");
        }

        // Check for directory traversal attempts
        if name.contains("..") || name.contains("/") || name.contains("\\") {
            bail!("Process name contains path characters");
        }

        Ok(())
    }

    /// Validate search query
    pub fn validate_search_query(query: &str) -> Result<()> {
        if query.len() > 100 {
            bail!("Search query too long");
        }

        // Prevent regex DoS
        if query.contains("*") || query.contains("+") || query.contains("?") {
            bail!("Search query contains regex characters");
        }

        Ok(())
    }

    /// Validate refresh interval
    pub fn validate_refresh_interval(interval: u64) -> Result<()> {
        if interval < 1 || interval > 60 {
            bail!("Refresh interval must be between 1 and 60 seconds");
        }
        Ok(())
    }

    /// Sanitize string for safe display
    pub fn sanitize_for_display(input: &str) -> String {
        input
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".-_:@".contains(*c))
            .take(100) // Limit length
            .collect()
    }

    /// Check if process name is in system critical list
    pub fn is_critical_system_process(name: &str) -> bool {
        const CRITICAL_PROCESSES: &[&str] = &[
            "kernel_task",
            "launchd",
            "init",
            "systemd",
            "WindowServer",
            "loginwindow",
            "mds",
            "mdworker",
            "spotlight",
            "coreaudiod",
            "VTDecoderXPCService",
        ];

        CRITICAL_PROCESSES.iter().any(|&p| p == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_validation() {
        assert!(Validator::validate_port(0).is_err());
        assert!(Validator::validate_port(80).is_ok()); // Privileged but valid
        assert!(Validator::validate_port(8080).is_ok());
        assert!(Validator::validate_port(65535).is_ok());
    }

    #[test]
    fn test_pid_validation() {
        assert!(Validator::validate_pid(0).is_err());
        assert!(Validator::validate_pid(1).is_err());
        assert!(Validator::validate_pid(1234).is_ok());
    }

    #[test]
    fn test_process_name_validation() {
        assert!(Validator::validate_process_name("").is_err());
        assert!(Validator::validate_process_name("valid_process").is_ok());
        assert!(Validator::validate_process_name("valid-process.exe").is_ok());
        assert!(Validator::validate_process_name("../etc/passwd").is_err());
        assert!(Validator::validate_process_name("process/with/path").is_err());
        assert!(Validator::validate_process_name("process;rm -rf /").is_err());
        
        let long_name = "a".repeat(300);
        assert!(Validator::validate_process_name(&long_name).is_err());
    }

    #[test]
    fn test_search_validation() {
        assert!(Validator::validate_search_query("normal search").is_ok());
        assert!(Validator::validate_search_query("port:8080").is_ok());
        assert!(Validator::validate_search_query(".*dangerous.*").is_err());
        
        let long_query = "a".repeat(200);
        assert!(Validator::validate_search_query(&long_query).is_err());
    }

    #[test]
    fn test_sanitize() {
        assert_eq!(
            Validator::sanitize_for_display("normal text"),
            "normal text"
        );
        assert_eq!(
            Validator::sanitize_for_display("text<script>alert()</script>"),
            "textscriptalertscript"
        );
    }

    #[test]
    fn test_critical_processes() {
        assert!(Validator::is_critical_system_process("kernel_task"));
        assert!(Validator::is_critical_system_process("launchd"));
        assert!(!Validator::is_critical_system_process("firefox"));
    }
}