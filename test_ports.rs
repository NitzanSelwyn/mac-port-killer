use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags};

fn main() {
    println!("Testing netstat2 library...");
    
    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = ProtocolFlags::TCP | ProtocolFlags::UDP;
    
    match get_sockets_info(af_flags, proto_flags) {
        Ok(sockets) => {
            println!("Found {} sockets", sockets.len());
            for (i, socket) in sockets.iter().take(5).enumerate() {
                println!("Socket {}: {:?}", i + 1, socket);
            }
        }
        Err(e) => {
            println!("Error getting sockets: {}", e);
        }
    }
}