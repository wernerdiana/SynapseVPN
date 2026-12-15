use std::env;
use vpn_observability::init_observability;

mod client;
mod server;
mod session;

mod crypto {
    pub mod obfuscator;
}

mod protocols {
    pub mod socks5;
}

mod transport {
    pub mod tcp;
    pub mod tls;
    pub mod websocket;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_observability();

    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    let key: u8 = 0x5A; // Тестовый ключ обфускации

    match mode {
        "server" => {
            let bind_addr = args.get(2).map(|s| s.as_str()).unwrap_or("127.0.0.1:9000");
            tracing::info!("Starting SynapseVPN Server on {}", bind_addr);
            server::run_server(bind_addr, key).await?;
        }
        "client" => {
            let local_addr = args.get(2).map(|s| s.as_str()).unwrap_or("127.0.0.1:1080");
            let server_addr = args.get(3).map(|s| s.as_str()).unwrap_or("127.0.0.1:9000");
            tracing::info!("Starting SynapseVPN Client on {} -> {}", local_addr, server_addr);
            client::run_client(local_addr, server_addr, key).await?;
        }
        _ => {
            eprintln!("Usage:");
            eprintln!("  cargo run -p vpn_tunnel -- server [bind_addr]");
            eprintln!("  cargo run -p vpn_tunnel -- client [local_socks_addr] [server_addr]");
        }
    }

    Ok(())
}
