use std::sync::Arc;
use chrono::Utc;
use sqlx::PgPool;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;
use vpn_domain::user::SubscriptionStatus;
use vpn_infra::database::user_repository::PostgresUserRepository;

use crate::crypto::obfuscator::Obfuscator;
use crate::session::relay_stream;
use crate::transport::tcp::SecureTransport;
use crate::transport::tls::{create_server_acceptor_from_pem, wrap_with_tls_server};

pub async fn run_server(
    bind_addr: &str,
    secret_key: &str,
    tls_cert: Option<&str>,
    tls_key: Option<&str>,
    pool: PgPool,
    node_id: Option<Uuid>,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(bind_addr).await?;
    let obfuscator = Obfuscator::from_passphrase(secret_key);
    let user_repo = Arc::new(PostgresUserRepository::new(pool.clone()));

    let tls_acceptor = match (tls_cert, tls_key) {
        (Some(cert), Some(key)) => {
            tracing::info!("TLS mode enabled with cert={} key={}", cert, key);
            Some(create_server_acceptor_from_pem(cert, key).map_err(|e| e as Box<dyn std::error::Error>)?)
        }
        _ => None,
    };

    tracing::info!(
        "SynapseVPN Server listening on {} (node_id={:?})",
        bind_addr,
        node_id
    );

    loop {
        let (raw_socket, peer_addr) = listener.accept().await?;
        let obs = obfuscator.clone();
        let acceptor = tls_acceptor.clone();
        let repo = user_repo.clone();
        let db = pool.clone();

        tokio::spawn(async move {
            if let Some(acc) = acceptor {
                match wrap_with_tls_server(raw_socket, &acc).await {
                    Ok(tls_stream) => {
                        let transport = SecureTransport::from_stream(tls_stream, obs);
                        handle_tunnel_session(transport, peer_addr, repo, db, node_id).await;
                    }
                    Err(e) => tracing::error!("TLS handshake failed from {}: {}", peer_addr, e),
                }
            } else {
                let transport = SecureTransport::from_stream(raw_socket, obs);
                handle_tunnel_session(transport, peer_addr, repo, db, node_id).await;
            }
        });
    }
}

async fn handle_tunnel_session<S>(
    mut client_transport: SecureTransport<S>,
    peer_addr: std::net::SocketAddr,
    user_repo: Arc<PostgresUserRepository>,
    pool: PgPool,
    node_id: Option<Uuid>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut uid_buf = [0u8; 16];
    if let Err(e) = client_transport.read_exact(&mut uid_buf).await {
        tracing::error!("Failed to read user_id from {}: {}", peer_addr, e);
        return;
    }
    let user_id = Uuid::from_bytes(uid_buf);

    // 1. Проверяем юзера и подписку в Postgres
    let user = match user_repo.find_by_id(user_id).await {
        Ok(Some(u)) => u,
        Ok(None) => {
            tracing::warn!("Rejected unknown user {} from {}", user_id, peer_addr);
            return;
        }
        Err(e) => {
            tracing::error!("DB error checking user {}: {}", user_id, e);
            return;
        }
    };

    if user.subscription_status != SubscriptionStatus::Active {
        tracing::warn!("Rejected user {} (status {:?})", user_id, user.subscription_status);
        return;
    }
    if Utc::now() >= user.expires_at {
        tracing::warn!("Rejected expired user {}", user_id);
        return;
    }
    if user.traffic_used_bytes >= user.traffic_limit_bytes {
        tracing::warn!("Rejected user {} (traffic limit reached)", user_id);
        return;
    }

    // 2. Читаем целевой адрес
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

    // 3. Инкрементим нагрузку ноды
    if let Some(nid) = node_id {
        if let Err(e) = sqlx::query("UPDATE vpn_nodes SET current_load = current_load + 1 WHERE id = $1")
            .bind(nid)
            .execute(&pool)
            .await
        {
            tracing::error!("Failed to increment load on node {}: {}", nid, e);
        }
    }

    tracing::info!("Authorized user {} -> {} ({})", user_id, target_addr, peer_addr);

    match TcpStream::connect(&target_addr).await {
        Ok(mut remote_stream) => {
            if let Ok((up, down)) = relay_stream(&mut client_transport, &mut remote_stream).await {
                let total = (up + down) as i64;
                tracing::info!(
                    "Session user={} target={} closed (up: {} B, down: {} B)",
                    user_id,
                    target_addr,
                    up,
                    down
                );

                // 4. Списываем трафик юзеру
                if total > 0 {
                    if let Err(e) = sqlx::query(
                        "UPDATE users SET traffic_used_bytes = traffic_used_bytes + $1 WHERE id = $2",
                    )
                    .bind(total)
                    .bind(user_id)
                    .execute(&pool)
                    .await
                    {
                        tracing::error!("Failed to update traffic for user {}: {}", user_id, e);
                    }
                }
            }
        }
        Err(e) => tracing::error!("Failed to connect to {}: {}", target_addr, e),
    }

    // 5. Декрементим нагрузку ноды
    if let Some(nid) = node_id {
        if let Err(e) = sqlx::query(
            "UPDATE vpn_nodes SET current_load = GREATEST(current_load - 1, 0) WHERE id = $1",
        )
        .bind(nid)
        .execute(&pool)
        .await
        {
            tracing::error!("Failed to decrement load on node {}: {}", nid, e);
        }
    }
}
