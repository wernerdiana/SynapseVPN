use tokio::net::TcpListener;
use tokio::net::TcpStream;
use crate::crypto::obfuscator::Obfuscator;
use crate::session::relay_stream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub async fn run_server(bind_addr: &str, obfuscation_key: u8) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!("SynapseVPN Server is listening on {}", bind_addr);

    let obfuscator = Obfuscator::new(obfuscation_key);

    loop {
        let (mut socket, peer_addr) = listener.accept().await?;
        tracing::info!("Accepted new connection from {}", peer_addr);

        let obs = obfuscator.clone();
        tokio::spawn(async move {
            // 1. Читаем длину и сам целевой адрес, который прислал клиент
            let mut len_buf = [0u8; 2];
            if let Err(e) = socket.read_exact(&mut len_buf).await {
                tracing::error!("Failed to read target address length from {}: {}", peer_addr, e);
                return;
            }
            let target_len = u16::from_be_bytes(len_buf) as usize;
            
            let mut target_buf = vec![0u8; target_len];
            if let Err(e) = socket.read_exact(&mut target_buf).await {
                tracing::error!("Failed to read target address from {}: {}", peer_addr, e);
                return;
            }

            // Деобфусцируем адрес назначения, если он был замаскирован
            let decrypted_target = obs.deobfuscate(&target_buf);
            let target_addr = match String::from_utf8(decrypted_target.to_vec()) {
                Ok(addr) => addr,
                Err(e) => {
                    tracing::error!("Invalid target address encoding: {}", e);
                    return;
                }
            };

            tracing::info!("Connecting to target destination: {} for client {}", target_addr, peer_addr);

            // 2. Подключаемся к реальному целевому серверу
            match TcpStream::connect(&target_addr).await {
                Ok(mut remote_stream) => {
                    tracing::info!("Successfully connected to target {}", target_addr);

                    // 3. Запускаем релей между клиентом (нашим сокетом) и удаленным сервером
                    match relay_stream(&mut socket, &mut remote_stream).await {
                        Ok((from_client, to_client)) => {
                            tracing::info!(
                                "Session with {} finished. Sent: {} bytes, Received: {} bytes",
                                target_addr, from_client, to_client
                            );
                        }
                        Err(e) => {
                            tracing::error!("Relay error for {}: {}", target_addr, e);
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to connect to target {}: {}", target_addr, e);
                }
            }
        });
    }
}