use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Socks5Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unsupported SOCKS version: {0}")]
    UnsupportedVersion(u8),
    #[error("Authentication failed or unsupported method")]
    AuthFailed,
    #[error("Unsupported command: {0}")]
    UnsupportedCommand(u8),
    #[error("Unsupported address type: {0}")]
    UnsupportedAddressType(u8),
}

/// Адрес назначения, запрошенный клиентом SOCKS5
#[derive(Debug, Clone)]
pub enum SocksAddress {
    IpV4([u8; 4], u16),
    Domain(String, u16),
    IpV6([u8; 16], u16),
}

impl std::fmt::Display for SocksAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SocksAddress::IpV4(ip, port) => {
                write!(f, "{}.{}.{}.{}:{}", ip[0], ip[1], ip[2], ip[3], port)
            }
            SocksAddress::Domain(domain, port) => {
                write!(f, "{}:{}", domain, port)
            }
            SocksAddress::IpV6(ip, port) => {
                let addr = std::net::Ipv6Addr::from(*ip);
                write!(f, "[{}]:{}", addr, port)
            }
        }
    }
}

/// Выполняет базовый SOCKS5 handshake и считывает целевой адрес
pub async fn handle_socks5_handshake<I>(stream: &mut I) -> Result<SocksAddress, Socks5Error>
where
    I: AsyncRead + AsyncWrite + Unpin,
{
    // 1. Читаем заголовок приветствия: [VER, NMETHODS, METHODS...]
    let mut buf = [0u8; 2];
    stream.read_exact(&mut buf).await?;

    let version = buf[0];
    if version != 0x05 {
        return Err(Socks5Error::UnsupportedVersion(version));
    }

    let nmethods = buf[1] as usize;
    let mut methods = vec![0u8; nmethods];
    stream.read_exact(&mut methods).await?;

    // Отвечаем клиенту: выбираем метод без аутентификации (0x00)
    stream.write_all(&[0x05, 0x00]).await?;

    // 2. Читаем запрос клиента: [VER, CMD, RSV, ATYP, DST.ADDR, DST.PORT]
    let mut header = [0u8; 4];
    stream.read_exact(&mut header).await?;

    let _ver = header[0];
    let cmd = header[1];
    let atyp = header[3];

    // Поддерживаем только команду CONNECT (0x01)
    if cmd != 0x01 {
        return Err(Socks5Error::UnsupportedCommand(cmd));
    }

    let addr = match atyp {
        // IPv4
        0x01 => {
            let mut ip = [0u8; 4];
            stream.read_exact(&mut ip).await?;
            let mut port_buf = [0u8; 2];
            stream.read_exact(&mut port_buf).await?;
            let port = u16::from_be_bytes(port_buf);
            SocksAddress::IpV4(ip, port)
        }
        // Доменное имя
        0x03 => {
            let mut len_buf = [0u8; 1];
            stream.read_exact(&mut len_buf).await?;
            let len = len_buf[0] as usize;
            let mut domain_buf = vec![0u8; len];
            stream.read_exact(&mut domain_buf).await?;
            let domain = String::from_utf8_lossy(&domain_buf).to_string();

            let mut port_buf = [0u8; 2];
            stream.read_exact(&mut port_buf).await?;
            let port = u16::from_be_bytes(port_buf);
            SocksAddress::Domain(domain, port)
        }
        // IPv6
        0x04 => {
            let mut ip = [0u8; 16];
            stream.read_exact(&mut ip).await?;
            let mut port_buf = [0u8; 2];
            stream.read_exact(&mut port_buf).await?;
            let port = u16::from_be_bytes(port_buf);
            SocksAddress::IpV6(ip, port)
        }
        other => return Err(Socks5Error::UnsupportedAddressType(other)),
    };

    // 3. Отправляем клиенту успешный ответ (SOCKS5 reply)
    // [VER, REP, RSV, ATYP, BND.ADDR, BND.PORT]
    let response = [0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
    stream.write_all(&response).await?;

    Ok(addr)
}