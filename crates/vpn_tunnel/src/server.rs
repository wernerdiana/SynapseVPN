use tokio::net::{TcpListener, TcpStream};
use tokio::io::AsyncReadExt;
use crate::crypto::obfuscator::Obfuscator;
use crate::transport::tcp::TcpTransport;
use crate::session::relay_stream;

pub async fn run_server(bind_addr: &str, obfuscation_key: u8) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!("SynapseVPN Server is listening on {}", bind_addr);

    let obfuscator = Obfuscator::new(obfuscation_key);

    loop {
        let (raw_socket, peer_addr) = listener.accept().await?;
        tracing::info!("Accepted new connection from {}", peer_addr);

        let obs = obfuscator.clone();
        tokio::spawn(async move {
            // Оборачиваем сокет в TcpTransport — он сам снимет XOR со всего потока
            let mut client_transport = TcpTransport::from_stream(raw_socket, Some(obs));

            let mut len_buf = [0u8; 2];
            if let Err(e) = client_transport.read_exact(&mut len_buf).await {
                tracing::error!("Failed to read target address length from {}: {}", peer_addr, e);
                return;
            }
            let target_len = u16::from_be_bytes(len_buf) as usize;

            let mut target_buf = vec![0u8; target_len];
            if let Err(e) = client_transport.read_exact(&mut target_buf).await {
                tracing::error!("Failed to read target address from {}: {}", peer_addr, e);
                return;
            }

            let target_addr = match String::from_utf8(target_buf) {
                Ok(addr) => addr,
                Err(e) => {
                    tracing::error!("Invalid target address encoding: {}", e);
                    return;
                }
            };

            tracing::info!("Connecting to target destination: {} for client {}", target_addr, peer_addr);

            match TcpStream::connect(&target_addr).await {
                Ok(mut remote_stream) => {
                    tracing::info!("Successfully connected to target {}", target_addr);

                    match relay_stream(&mut client_transport, &mut remote_stream).await {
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
