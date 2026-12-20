use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use crate::crypto::obfuscator::Obfuscator;
use crate::protocols::socks5::handle_socks5_handshake;
use crate::session::relay_stream;
use crate::transport::tcp::SecureTransport;

pub async fn run_client(
    local_addr: &str,
    server_addr: &str,
    obfuscation_key: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(local_addr).await?;
    tracing::info!(
        "SynapseVPN Client started on {}, forwarding to {}",
        local_addr,
        server_addr
    );

    let key_bytes: [u8; 32] = obfuscation_key.as_bytes().try_into().map_err(|_| "secret_key должен быть ровно 32 байта")?;
    let obfuscator = Obfuscator::new(&key_bytes);

    loop {
        let (mut socket, peer_addr) = listener.accept().await?;
        tracing::info!("Accepted local connection from {}", peer_addr);

        let srv_addr = server_addr.to_string();
        let obs = obfuscator.clone();

        tokio::spawn(async move {
            let target = match handle_socks5_handshake(&mut socket).await {
                Ok(target) => target,
                Err(e) => {
                    tracing::error!("SOCKS5 handshake error from {}: {}", peer_addr, e);
                    return;
                }
            };

            tracing::info!("Tunneling request for target: {:?}", target);

            let mut remote_transport = match SecureTransport::connect(&srv_addr, obs).await {
                Ok(transport) => transport,
                Err(e) => {
                    tracing::error!("Failed to connect to remote server {}: {}", srv_addr, e);
                    return;
                }
            };

            tracing::info!("Connected to remote server {}", srv_addr);

            let target_str = target.to_string();
            let target_bytes = target_str.as_bytes();
            let Ok(target_len) = u16::try_from(target_bytes.len()) else {
                tracing::error!("Target address too long: {} bytes", target_bytes.len());
                return;
            };

            // SecureTransport сам применит XOR-обфускацию ко всему потоку
            if let Err(e) = remote_transport.write_all(&target_len.to_be_bytes()).await {
                tracing::error!("Failed to send target length: {}", e);
                return;
            }
            if let Err(e) = remote_transport.write_all(target_bytes).await {
                tracing::error!("Failed to send target address: {}", e);
                return;
            }
            if let Err(e) = remote_transport.flush().await {
                tracing::error!("Failed to flush handshake header: {}", e);
                return;
            }

            match relay_stream(&mut socket, &mut remote_transport).await {
                Ok((from_client, to_client)) => {
                    tracing::info!(
                        "Session with {} closed. Sent: {} bytes, Received: {} bytes",
                        target_str,
                        from_client,
                        to_client
                    );
                }
                Err(e) => {
                    tracing::error!("Relay error for {}: {}", target_str, e);
                }
            }
        });
    }
}
