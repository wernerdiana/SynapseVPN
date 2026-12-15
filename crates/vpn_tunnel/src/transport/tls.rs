use tokio::net::TcpStream;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;
use std::sync::Arc;
use tokio_rustls::client::TlsStream as TokioTlsClientStream;

/// Создает конфигурацию TLS-клиента для rustls 0.23+
pub fn create_insecure_client_config() -> Result<Arc<ClientConfig>, Box<dyn std::error::Error>> {
    let mut root_store = RootCertStore::empty();
    
    root_store.extend(
        webpki_roots::TLS_SERVER_ROOTS
            .iter()
            .cloned()
    );

    let config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();

    Ok(Arc::new(config))
}

/// Обертка для подключения по TLS поверх TCP
pub async fn wrap_with_tls_client(
    stream: TcpStream,
    domain: &str,
    config: Arc<ClientConfig>,
) -> Result<TokioTlsClientStream<TcpStream>, Box<dyn std::error::Error>> {
    let connector = TlsConnector::from(config);
    let server_name = rustls_pki_types::ServerName::try_from(domain.to_string())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

    let tls_stream = connector.connect(server_name, stream).await?;
    Ok(tls_stream)
}