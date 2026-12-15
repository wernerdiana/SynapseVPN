use tokio::net::TcpStream;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use std::pin::Pin;
use std::task::{Context, Poll};
use crate::crypto::obfuscator::Obfuscator;

pub struct TcpTransport {
    stream: TcpStream,
    obfuscator: Option<Obfuscator>,
}

impl TcpTransport {
    pub async fn connect(addr: &str, obfuscator: Option<Obfuscator>) -> Result<Self, std::io::Error> {
        let stream = TcpStream::connect(addr).await?;
        Ok(Self { stream, obfuscator })
    }

    pub fn from_stream(stream: TcpStream, obfuscator: Option<Obfuscator>) -> Self {
        Self { stream, obfuscator }
    }
}


impl AsyncRead for TcpTransport {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let mut pin = self.as_mut();
        let mut inner_buf = vec![0; buf.remaining()];
        let mut dest = ReadBuf::new(&mut inner_buf);
        
        match Pin::new(&mut pin.stream).poll_read(cx, &mut dest) {
            Poll::Ready(Ok(())) => {
                let filled = dest.filled();
                let data = filled;
                
                let recovered = if let Some(obs) = &pin.obfuscator {
                    obs.deobfuscate(data).to_vec()
                } else {
                    data.to_vec()
                };
                
                buf.put_slice(&recovered);
                Poll::Ready(Ok(()))
            }
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl AsyncWrite for TcpTransport {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize, std::io::Error>> {
        let mut pin = self.as_mut();
        
        let obfuscated = if let Some(obs) = &pin.obfuscator {
            obs.obfuscate(buf).to_vec()
        } else {
            buf.to_vec()
        };

        match Pin::new(&mut pin.stream).poll_write(cx, &obfuscated) {
            Poll::Ready(Ok(_)) => Poll::Ready(Ok(buf.len())),
            other => other,
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}