use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};

use crate::crypto::obfuscator::Obfuscator;
use crate::session::relay_stream;
use crate::transport::tcp::SecureTransport;
use crate::transport::tls::{create_server_acceptor_from_pem, wrap_with_tls_server};

pub async fn run_server(
    bind_addr: &str,
    secret_key: &str,
    tls_cert: Option<&str>,
    tls_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(bind_addr).await?;
    let obfuscator = Obfuscator::from_passphrase(secret_key);
    let tls_acceptor = match (tls_cert, tls_key) {
        (Some(cert), Some(key)) => {
            tracing::info!("TLS mode enabled with cert={} key={}", cert, key);
            Some(create_server_acceptor_from_pem(cert, key).map_err(|e| e as Box<dyn std::error::Error>)?)
        }
        _ => None,
    };

    tracing::info!("SynapseVPN Server listening on {}", bind_addr);

    loop {
        let (raw_socket, peer_addr) = listener.accept().await?;
        let obs = obs_clone(&obfuscator);
        let acceptor = tls_acceptor.clone();

        tokio::spawn(async move {
            if let Some(acc) = acceptor {
                match wrap_with_tls_server(raw_socket, &acc).await {
                    Ok(tls_stream) => {
                        let transport = SecureTransport::from_stream(tls_stream, obs);
                        handle_tunnel_session(transport, peer_addr).await;
                    }
                    Err(e) => tracing::error!("TLS handshake failed from {}: {}", peer_addr, e),
                }
            } else {
                let transport = SecureTransport::from_stream(raw_socket, obs);
                handle_tunnel_session(transport, peer_addr).await;
            }
        });
    }
}

fn obs_clone(obs: &Obfuscator) -> Obfuscator {
    obs.clone()
}

async fn handle_tunnel_session<S>(mut client_transport: SecureTransport<S>, peer_addr: std::net::SocketAddr)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut len_buf = [0u8; 2];
    if let Err(e) = client_transport.read_exact(&mut len_buf).await {
        tracing::error!("Failed to read target length from {}: {}", peer_addr, e);
        return;
    }
    let target_len = u16::from_be_bytes(len_buf) as usize;

    let mut target_buf = vec![0u8; target_len];
    if let Err(e) = client_transport.read_exact(&mut target_buf).await {
        tracing::error!("Failed to read target address from {}: {}", peer_addr, e);
        return;
    }

    let Ok(target_addr) = String::from_utf8(target_buf) else {
        tracing::error!("Invalid UTF-8 target address from {}", peer_addr);
        return;
    };

    tracing::info!("Connecting {} -> {}", peer_addr, target_addr);

    match TcpStream::connect(&target_addr).await {
        Ok(mut remote_stream) => {
            if let Ok((up, down)) = relay_stream(&mut client_transport, &mut remote_stream).await {
                tracing::info!("Session {} closed (up: {} B, down: {} B)", target_addr, up, down);
            }
        }
        Err(e) => tracing::error!("Failed to connect to {}: {}", target_addr, e),
    }
}
