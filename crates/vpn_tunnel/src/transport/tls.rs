use std::sync::Arc;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream as TokioTlsClientStream;
use tokio_rustls::rustls::{ClientConfig, RootCertStore, ServerConfig};
use tokio_rustls::server::TlsStream as TokioTlsServerStream;
use tokio_rustls::{TlsAcceptor, TlsConnector};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Строгая конфигурация TLS-клиента (проверка по системным корням webpki-roots)
pub fn create_client_config() -> Result<Arc<ClientConfig>, BoxError> {
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();

    Ok(Arc::new(config))
}

/// Оборачивает исходящий TCP-поток в клиентский TLS
pub async fn wrap_with_tls_client(
    stream: TcpStream,
    domain: &str,
    config: Arc<ClientConfig>,
) -> Result<TokioTlsClientStream<TcpStream>, BoxError> {
    let connector = TlsConnector::from(config);
    let server_name = ServerName::try_from(domain.to_string())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

    let tls_stream = connector.connect(server_name, stream).await?;
    Ok(tls_stream)
}

/// Создает боевой TLS-акцептор сервера из PEM-файлов (Let's Encrypt и др.)
pub fn create_server_acceptor_from_pem(
    cert_path: &str,
    key_path: &str,
) -> Result<TlsAcceptor, BoxError> {
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_path)?
        .collect::<Result<Vec<_>, _>>()?;
    if certs.is_empty() {
        return Err(format!("No certificates found in {}", cert_path).into());
    }

    let key = PrivateKeyDer::from_pem_file(key_path)?;

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)?;

    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Оборачивает входящий TCP-поток в серверный TLS
pub async fn wrap_with_tls_server(
    stream: TcpStream,
    acceptor: &TlsAcceptor,
) -> Result<TokioTlsServerStream<TcpStream>, BoxError> {
    let tls_stream = acceptor.accept(stream).await?;
    Ok(tls_stream)
}
