use std::env;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;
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
    let secret_key = env::var("SYNAPSE_SECRET_KEY").map_err(|_| "Set SYNAPSE_SECRET_KEY env var")?;

    match mode {
        "server" => {
            let bind_addr = args.get(2).map(|s| s.as_str()).unwrap_or("127.0.0.1:9443");
            let tls_cert = args.get(3).map(|s| s.as_str());
            let tls_key = args.get(4).map(|s| s.as_str());

            let database_url = env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn".to_string());
            let pool = PgPoolOptions::new()
                .max_connections(10)
                .connect(&database_url)
                .await?;

            let node_id = env::var("NODE_ID")
                .ok()
                .and_then(|s| Uuid::parse_str(&s).ok());

            server::run_server(bind_addr, &secret_key, tls_cert, tls_key, pool, node_id).await?;
        }
        "client" => {
            let local_addr = args.get(2).map(|s| s.as_str()).unwrap_or("127.0.0.1:1080");
            let server_addr = args.get(3).map(|s| s.as_str()).unwrap_or("127.0.0.1:9443");
            let tls_domain = args.get(4).map(|s| s.as_str());

            let user_id_str = env::var("SYNAPSE_USER_ID")
                .map_err(|_| "Set SYNAPSE_USER_ID env var to your user UUID")?;
            let user_id = Uuid::parse_str(&user_id_str)?;

            client::run_client(local_addr, server_addr, &secret_key, tls_domain, user_id).await?;
        }
        _ => {
            eprintln!("Usage:");
            eprintln!("  DATABASE_URL=... [NODE_ID=...] cargo run -p vpn_tunnel -- server [bind_addr] [cert] [key]");
            eprintln!("  SYNAPSE_USER_ID=... cargo run -p vpn_tunnel -- client [local_socks_addr] [server_addr] [tls_domain]");
        }
    }

    Ok(())
}
