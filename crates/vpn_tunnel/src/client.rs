use tokio::net::TcpListener;
use tokio::io::AsyncWriteExt;
use crate::protocols::socks5::handle_socks5_handshake;
use crate::crypto::obfuscator::Obfuscator;
use crate::transport::tcp::TcpTransport;
use crate::session::relay_stream;

pub async fn run_client(
    local_addr: &str, 
    server_addr: &str, 
    obfuscation_key: u8
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(local_addr).await?;
    tracing::info!("SynapseVPN Client started on {}, forwarding to {}", local_addr, server_addr);

    let obfuscator = Obfuscator::new(obfuscation_key);

    loop {
        let (mut socket, peer_addr) = listener.accept().await?;
        tracing::info!("Accepted local connection from {}", peer_addr);

        let srv_addr = server_addr.to_string();
        let obs = obfuscator.clone();

        tokio::spawn(async move {
            match handle_socks5_handshake(&mut socket).await {
                Ok(target) => {
                    tracing::info!("Tunneling request for target: {:?}", target);
                    
                    match TcpTransport::connect(&srv_addr, Some(obs.clone())).await {
                        Ok(mut remote_transport) => {
                            tracing::info!("Connected to remote server {}", srv_addr);
                            
                            // Превращаем адрес цели в строку "host:port"
                            let target_str = target.to_string();
                            let target_bytes = target_str.as_bytes();
                            
                            // Обфусцируем адрес назначения
                            let obfuscated_target = obs.obfuscate(target_bytes);
                            let target_len = obfuscated_target.len() as u16;
                            
                            // Отправляем длину и сам замаскированный адрес серверу
                            if let Err(e) = remote_transport.write_all(&target_len.to_be_bytes()).await {
                                tracing::error!("Failed to send target length: {}", e);
                                return;
                            }
                            if let Err(e) = remote_transport.write_all(&obfuscated_target).await {
                                tracing::error!("Failed to send target address: {}", e);
                                return;
                            }

                            // Запускаем двунаправленный релей трафика
                            match relay_stream(&mut socket, &mut remote_transport).await {
                                Ok((from_client, to_client)) => {
                                    tracing::info!("Session closed. Sent: {} bytes, Received: {} bytes", from_client, to_client);
                                }
                                Err(e) => {
                                    tracing::error!("Relay error: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            tracing::error!("Failed to connect to remote server: {}", e);
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("SOCKS5 handshake error: {}", e);
                }
            }
        });
    }
}