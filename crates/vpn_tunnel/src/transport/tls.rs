use std::sync::Arc;
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream as TokioTlsClientStream;
use tokio_rustls::rustls::{ClientConfig, RootCertStore, ServerConfig};
use tokio_rustls::server::TlsStream as TokioTlsServerStream;
use tokio_rustls::{TlsAcceptor, TlsConnector};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};

/// Создает конфигурацию TLS-клиента для rustls 0.23+
pub fn create_insecure_client_config() -> Result<Arc<ClientConfig>, Box<dyn std::error::Error + Send + Sync>> {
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

/// Обертка для подключения по TLS поверх TCP (клиент)
pub async fn wrap_with_tls_client(
    stream: TcpStream,
    domain: &str,
    config: Arc<ClientConfig>,
) -> Result<TokioTlsClientStream<TcpStream>, Box<dyn std::error::Error + Send + Sync>> {
    let connector = TlsConnector::from(config);
    let server_name = ServerName::try_from(domain.to_string())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

    let tls_stream = connector.connect(server_name, stream).await?;
    Ok(tls_stream)
}

/// Создает TLS-акцептор для сервера с самоподписанным сертификатом (rcgen)
pub fn create_server_acceptor(
    domain: &str,
) -> Result<TlsAcceptor, Box<dyn std::error::Error + Send + Sync>> {
    let certified_key = rcgen::generate_simple_self_signed(vec![domain.to_string()])?;
    let cert_der = CertificateDer::from(certified_key.cert);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        certified_key.key_pair.serialize_der(),
    ));

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)?;

    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Обертка для входящего TLS-соединения поверх TCP (сервер)
pub async fn wrap_with_tls_server(
    stream: TcpStream,
    acceptor: &TlsAcceptor,
) -> Result<TokioTlsServerStream<TcpStream>, Box<dyn std::error::Error + Send + Sync>> {
    let tls_stream = acceptor.accept(stream).await?;
    Ok(tls_stream)
}
