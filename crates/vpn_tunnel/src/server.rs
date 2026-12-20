use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use chrono::Utc;
use sqlx::PgPool;
use tokio::io::{self, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;
use vpn_domain::user::SubscriptionStatus;
use vpn_infra::database::user_repository::PostgresUserRepository;

use crate::crypto::obfuscator::Obfuscator;
use crate::transport::tcp::SecureTransport;
use crate::transport::tls::{create_server_acceptor_from_pem, wrap_with_tls_server};

const FLUSH_INTERVAL: Duration = Duration::from_secs(10);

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
            Some(
                create_server_acceptor_from_pem(cert, key)
                    .map_err(|e| e as Box<dyn std::error::Error>)?,
            )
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

async fn copy_counted<R, W>(
    mut reader: R,
    mut writer: W,
    total: Arc<AtomicU64>,
    pending: Arc<AtomicU64>,
) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut buf = [0u8; 8192];
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            let _ = writer.shutdown().await;
            return Ok(());
        }
        writer.write_all(&buf[..n]).await?;
        total.fetch_add(n as u64, Ordering::Relaxed);
        pending.fetch_add(n as u64, Ordering::Relaxed);
    }
}

async fn flush_traffic(pool: &PgPool, user_id: Uuid, bytes: u64) -> Option<(i64, i64)> {
    if bytes == 0 {
        return None;
    }
    match sqlx::query_as::<_, (i64, i64)>(
        "UPDATE users SET traffic_used_bytes = traffic_used_bytes + $1 WHERE id = $2 RETURNING traffic_used_bytes, traffic_limit_bytes",
    )
    .bind(bytes as i64)
    .bind(user_id)
    .fetch_one(pool)
    .await
    {
        Ok(res) => Some(res),
        Err(e) => {
            tracing::error!("Failed to flush {} B for user {}: {}", bytes, user_id, e);
            None
        }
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
        tracing::warn!(
            "Rejected user {} (status {:?})",
            user_id,
            user.subscription_status
        );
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

    if let Some(nid) = node_id {
        if let Err(e) =
            sqlx::query("UPDATE vpn_nodes SET current_load = current_load + 1 WHERE id = $1")
                .bind(nid)
                .execute(&pool)
                .await
        {
            tracing::error!("Failed to increment load on node {}: {}", nid, e);
        }
    }

    tracing::info!(
        "Authorized user {} -> {} ({})",
        user_id,
        target_addr,
        peer_addr
    );

    match TcpStream::connect(&target_addr).await {
        Ok(remote_stream) => {
            let (c_read, c_write) = io::split(client_transport);
            let (r_read, r_write) = io::split(remote_stream);

            let total_up = Arc::new(AtomicU64::new(0));
            let total_down = Arc::new(AtomicU64::new(0));
            let pending = Arc::new(AtomicU64::new(0));

            let up_fut = copy_counted(c_read, r_write, total_up.clone(), pending.clone());
            let down_fut = copy_counted(r_read, c_write, total_down.clone(), pending.clone());

            let pool_flush = pool.clone();
            let pending_flush = pending.clone();
            let flusher = async move {
                let mut ticker = tokio::time::interval(FLUSH_INTERVAL);
                ticker.tick().await;
                loop {
                    ticker.tick().await;
                    let delta = pending_flush.swap(0, Ordering::Relaxed);
                    if let Some((used, limit)) = flush_traffic(&pool_flush, user_id, delta).await {
                        if used >= limit {
                            tracing::warn!(
                                "Disconnecting user {} mid-stream (quota reached: {}/{})",
                                user_id,
                                used,
                                limit
                            );
                            break;
                        }
                    }
                }
            };

            tokio::select! {
                _ = async { tokio::join!(up_fut, down_fut) } => {}
                _ = flusher => {}
            }

            let remaining = pending.swap(0, Ordering::Relaxed);
            flush_traffic(&pool, user_id, remaining).await;

            tracing::info!(
                "Session user={} target={} closed (up: {} B, down: {} B)",
                user_id,
                target_addr,
                total_up.load(Ordering::Relaxed),
                total_down.load(Ordering::Relaxed)
            );
        }
        Err(e) => tracing::error!("Failed to connect to {}: {}", target_addr, e),
    }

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
