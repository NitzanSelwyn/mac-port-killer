use anyhow::{Context, Result};
use netstat2::{
    get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, SocketInfo,
    TcpState,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use sysinfo::{Pid, System};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PortInfo {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub protocol: String,
    pub local_address: String,
    pub remote_address: Option<String>,
    pub state: String,
}

impl PortInfo {
    pub fn new(
        port: u16,
        pid: u32,
        process_name: String,
        protocol: String,
        local_address: String,
        remote_address: Option<String>,
        state: String,
    ) -> Self {
        Self {
            port,
            pid,
            process_name,
            protocol,
            local_address,
            remote_address,
            state,
        }
    }
}

pub struct PortMonitor {
    system: System,
}

impl PortMonitor {
    pub fn new() -> Self {
        Self {
            system: System::new_all(),
        }
    }

    pub fn refresh_system(&mut self) {
        self.system.refresh_processes();
    }

    pub fn get_active_ports(&mut self) -> Result<Vec<PortInfo>> {
        log::debug!("Starting port scan...");
        self.refresh_system();

        let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
        let proto_flags = ProtocolFlags::TCP | ProtocolFlags::UDP;

        log::debug!("Getting socket information with flags: {:?}, {:?}", af_flags, proto_flags);
        let sockets = get_sockets_info(af_flags, proto_flags)
            .context("Failed to get socket information")?;

        log::debug!("Found {} sockets from netstat2", sockets.len());
        let mut port_map: HashMap<u16, PortInfo> = HashMap::new();

        for socket in sockets {
            match socket.protocol_socket_info {
                ProtocolSocketInfo::Tcp(ref tcp_info) => {
                    if let Ok(port_info) = self.process_tcp_socket(&socket, tcp_info) {
                        if port_info.port > 0 {
                            port_map.insert(port_info.port, port_info);
                        }
                    }
                }
                ProtocolSocketInfo::Udp(ref udp_info) => {
                    if let Ok(port_info) = self.process_udp_socket(&socket, udp_info) {
                        if port_info.port > 0 {
                            port_map.insert(port_info.port, port_info);
                        }
                    }
                }
            }
        }

        let mut ports: Vec<PortInfo> = port_map.into_values().collect();
        ports.sort_by_key(|p| p.port);

        log::debug!("Returning {} unique ports", ports.len());
        Ok(ports)
    }

    fn process_tcp_socket(
        &self,
        socket: &SocketInfo,
        tcp_info: &netstat2::TcpSocketInfo,
    ) -> Result<PortInfo> {
        let local_port = tcp_info.local_port;
        let local_addr = tcp_info.local_addr.to_string();
        let remote_addr = if tcp_info.remote_port > 0 {
            Some(format!("{}:{}", tcp_info.remote_addr, tcp_info.remote_port))
        } else {
            None
        };

        let state = match tcp_info.state {
            TcpState::Listen => "LISTEN",
            TcpState::SynSent => "SYN_SENT",
            TcpState::SynReceived => "SYN_RECEIVED",
            TcpState::Established => "ESTABLISHED",
            TcpState::FinWait1 => "FIN_WAIT1",
            TcpState::FinWait2 => "FIN_WAIT2",
            TcpState::CloseWait => "CLOSE_WAIT",
            TcpState::Closing => "CLOSING",
            TcpState::LastAck => "LAST_ACK",
            TcpState::TimeWait => "TIME_WAIT",
            TcpState::Closed => "CLOSED",
            _ => "UNKNOWN",
        }
        .to_string();

        let process_name = self.get_process_name(socket.associated_pids.first().copied());

        Ok(PortInfo::new(
            local_port,
            socket.associated_pids.first().copied().unwrap_or(0),
            process_name,
            "TCP".to_string(),
            format!("{}:{}", local_addr, local_port),
            remote_addr,
            state,
        ))
    }

    fn process_udp_socket(
        &self,
        socket: &SocketInfo,
        udp_info: &netstat2::UdpSocketInfo,
    ) -> Result<PortInfo> {
        let local_port = udp_info.local_port;
        let local_addr = udp_info.local_addr.to_string();

        let process_name = self.get_process_name(socket.associated_pids.first().copied());

        Ok(PortInfo::new(
            local_port,
            socket.associated_pids.first().copied().unwrap_or(0),
            process_name,
            "UDP".to_string(),
            format!("{}:{}", local_addr, local_port),
            None,
            "ACTIVE".to_string(),
        ))
    }

    fn get_process_name(&self, pid: Option<u32>) -> String {
        if let Some(pid) = pid {
            if let Some(process) = self.system.process(Pid::from_u32(pid)) {
                return process.name().to_string();
            }
        }
        "Unknown".to_string()
    }

    pub fn get_port_by_number(&mut self, port_number: u16) -> Result<Option<PortInfo>> {
        let ports = self.get_active_ports()?;
        Ok(ports.into_iter().find(|p| p.port == port_number))
    }
}

pub fn get_active_ports_fallback() -> Result<Vec<PortInfo>> {
    use std::process::Command;

    log::debug!("Using lsof fallback method");
    let output = Command::new("lsof")
        .args(&["-iTCP", "-iUDP", "-P", "-n", "+c", "0"])
        .output()
        .context("Failed to execute lsof command")?;

    if !output.status.success() {
        anyhow::bail!("lsof command failed");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut ports = Vec::new();
    let mut seen_ports = HashMap::new();

    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 9 {
            let process_name = parts[0];
            let pid: u32 = parts[1].parse().unwrap_or(0);
            let protocol = if parts[7].contains("TCP") {
                "TCP"
            } else {
                "UDP"
            };

            if let Some(address_parts) = parts[8].split(':').last() {
                if let Ok(port) = address_parts.parse::<u16>() {
                    if !seen_ports.contains_key(&port) {
                        let state = if parts.len() > 9 {
                            parts[9].trim_matches(|c| c == '(' || c == ')').to_string()
                        } else {
                            "UNKNOWN".to_string()
                        };

                        let port_info = PortInfo::new(
                            port,
                            pid,
                            process_name.to_string(),
                            protocol.to_string(),
                            parts[8].to_string(),
                            None,
                            state,
                        );

                        seen_ports.insert(port, true);
                        ports.push(port_info);
                    }
                }
            }
        }
    }

    ports.sort_by_key(|p| p.port);
    log::debug!("lsof fallback found {} ports", ports.len());
    Ok(ports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_info_creation() {
        let port_info = PortInfo::new(
            8080,
            1234,
            "test_process".to_string(),
            "TCP".to_string(),
            "127.0.0.1:8080".to_string(),
            Some("192.168.1.1:443".to_string()),
            "ESTABLISHED".to_string(),
        );

        assert_eq!(port_info.port, 8080);
        assert_eq!(port_info.pid, 1234);
        assert_eq!(port_info.process_name, "test_process");
        assert_eq!(port_info.protocol, "TCP");
    }

    #[test]
    fn test_port_monitor_creation() {
        let monitor = PortMonitor::new();
        assert!(monitor.system.processes().len() >= 0);
    }
}