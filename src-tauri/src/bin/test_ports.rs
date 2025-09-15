use mac_port_killer_lib::port_monitor::{PortMonitor, get_active_ports_fallback};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();
    
    println!("Testing Mac Port Killer port monitoring...");
    
    // Test netstat2 approach
    println!("\n1. Testing netstat2 approach:");
    let mut monitor = PortMonitor::new();
    match monitor.get_active_ports() {
        Ok(ports) => {
            println!("✓ netstat2 found {} ports", ports.len());
            for port in ports.iter().take(5) {
                println!("  Port {}: {} ({})", port.port, port.process_name, port.protocol);
            }
        }
        Err(e) => {
            println!("✗ netstat2 failed: {}", e);
        }
    }
    
    // Test lsof fallback
    println!("\n2. Testing lsof fallback:");
    match get_active_ports_fallback() {
        Ok(ports) => {
            println!("✓ lsof found {} ports", ports.len());
            for port in ports.iter().take(5) {
                println!("  Port {}: {} ({})", port.port, port.process_name, port.protocol);
            }
        }
        Err(e) => {
            println!("✗ lsof failed: {}", e);
        }
    }
}