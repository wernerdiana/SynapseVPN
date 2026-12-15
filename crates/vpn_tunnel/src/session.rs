use tokio::io::{AsyncRead, AsyncWrite, copy_bidirectional};

/// Управляет двунарправленной пересылкой данных между локальным сокетом и туннелем
pub async fn relay_stream<A, B>(local: &mut A, remote: &mut B) -> Result<(u64, u64), std::io::Error>
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    copy_bidirectional(local, remote).await
}