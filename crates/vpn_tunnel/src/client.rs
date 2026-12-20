use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

use crate::crypto::obfuscator::Obfuscator;
use crate::protocols::socks5::handle_socks5_handshake;
use crate::session::relay_stream;
use crate::transport::tcp::SecureTransport;
use crate::transport::tls::{create_client_config, wrap_with_tls_client};

pub async fn run_client(
    local_addr: &str,
    server_addr: &str,
    obfuscation_key: &str,
    tls_domain: Option<&str>,
    user_id: Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(local_addr).await?;
    tracing::info!(
        "SynapseVPN Client started on {}, forwarding to {} (user_id={})",
        local_addr,
        server_addr,
        user_id
    );

    let key_bytes: [u8; 32] = obfuscation_key
        .as_bytes()
        .try_into()
        .map_err(|_| "secret_key must be exactly 32 bytes")?;
    let obfuscator = Obfuscator::new(&key_bytes);

    let tls_config = match tls_domain {
        Some(domain) => {
            tracing::info!("TLS mode enabled for SNI domain: {}", domain);
            Some(create_client_config().map_err(|e| e as Box<dyn std::error::Error>)?)
        }
        None => None,
    };

    loop {
        let (mut socket, peer_addr) = listener.accept().await?;
        tracing::info!("Accepted local connection from {}", peer_addr);

        let srv_addr = server_addr.to_string();
        let obs = obfuscator.clone();
        let cfg = tls_config.clone();
        let domain_opt = tls_domain.map(|s| s.to_string());

        tokio::spawn(async move {
            let target = match handle_socks5_handshake(&mut socket).await {
                Ok(target) => target,
                Err(e) => {
                    tracing::error!("SOCKS5 handshake error from {}: {}", peer_addr, e);
                    return;
                }
            };

            tracing::info!("Tunneling request for target: {:?}", target);
            let target_str = target.to_string();

            if let (Some(tls_cfg), Some(domain)) = (cfg, domain_opt) {
                let raw_stream = match TcpStream::connect(&srv_addr).await {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::error!("Failed to connect to remote server {}: {}", srv_addr, e);
                        return;
                    }
                };
                match wrap_with_tls_client(raw_stream, &domain, tls_cfg).await {
                    Ok(tls_stream) => {
                        let transport = SecureTransport::from_stream(tls_stream, obs);
                        forward_session(&mut socket, transport, &srv_addr, &target_str, user_id).await;
                    }
                    Err(e) => tracing::error!("TLS handshake failed with {}: {}", domain, e),
                }
            } else {
                match SecureTransport::connect(&srv_addr, obs).await {
                    Ok(transport) => {
                        forward_session(&mut socket, transport, &srv_addr, &target_str, user_id).await;
                    }
                    Err(e) => {
                        tracing::error!("Failed to connect to remote server {}: {}", srv_addr, e);
                    }
                }
            }
        });
    }
}

async fn forward_session<S>(
    socket: &mut TcpStream,
    mut remote_transport: SecureTransport<S>,
    srv_addr: &str,
    target_str: &str,
    user_id: Uuid,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    tracing::info!("Connected to remote server {}", srv_addr);

    let target_bytes = target_str.as_bytes();
    let Ok(target_len) = u16::try_from(target_bytes.len()) else {
        tracing::error!("Target address too long: {} bytes", target_bytes.len());
        return;
    };

    if let Err(e) = remote_transport.write_all(user_id.as_bytes()).await {
        tracing::error!("Failed to send user_id: {}", e);
        return;
    }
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

    match relay_stream(socket, &mut remote_transport).await {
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
}
