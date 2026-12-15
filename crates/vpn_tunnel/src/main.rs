use vpn_observability::init_observability;

// Объявляем модули нашей архитектуры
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

    tracing::info!("Starting SynapseVPN Tunnel v0.1.0...");

    // Проверяем, что модули на месте
    tracing::info!("Modules loaded: crypto, protocols, transport, client, server, session.");

    Ok(())
}