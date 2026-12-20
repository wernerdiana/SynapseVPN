use futures::Sink;
use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_util::codec::{Framed, LengthDelimitedCodec};
use tokio_util::io::StreamReader;
use tokio_util::sync::PollSender;

use crate::crypto::obfuscator::Obfuscator;

pub struct SecureTransport<S> {
    reader: StreamReader<
        Pin<Box<dyn futures::Stream<Item = Result<Bytes, io::Error>> + Send>>,
        Bytes,
    >,
    writer: PollSender<Bytes>,
    _marker: std::marker::PhantomData<S>,
}

impl SecureTransport<TcpStream> {
    pub async fn connect(addr: &str, obfuscator: Obfuscator) -> io::Result<Self> {
        let stream = TcpStream::connect(addr).await?;
        Ok(Self::from_stream(stream, obfuscator))
    }
}

impl<S> SecureTransport<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    pub fn from_stream(stream: S, obfuscator: Obfuscator) -> Self {
        let framed = Framed::new(stream, LengthDelimitedCodec::new());
        let (mut sink, stream) = framed.split();

        let obs_in = obfuscator.clone();
        let decrypted_stream = Box::pin(stream.map(move |res| {
            let bytes = res?;
            let plain = obs_in.open(&bytes)?;
            Ok(Bytes::from(plain))
        }));

        let (tx, mut rx) = tokio::sync::mpsc::channel::<Bytes>(64);
        let obs_out = obfuscator;
        tokio::spawn(async move {
            while let Some(plain) = rx.recv().await {
                for chunk in plain.chunks(16 * 1024) {
                    let Ok(sealed) = obs_out.seal(chunk) else {
                        return;
                    };
                    if sink.send(sealed).await.is_err() {
                        return;
                    }
                }
            }
            let _ = sink.close().await;
        });

        Self {
            reader: StreamReader::new(decrypted_stream),
            writer: PollSender::new(tx),
            _marker: std::marker::PhantomData,
        }
    }
}

impl<S: Unpin> AsyncRead for SecureTransport<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.reader).poll_read(cx, buf)
    }
}

impl<S: Unpin> AsyncWrite for SecureTransport<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match Pin::new(&mut self.writer).poll_ready(cx) {
            Poll::Ready(Ok(())) => {
                let data = Bytes::copy_from_slice(buf);
                Pin::new(&mut self.writer)
                    .start_send(data)
                    .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "tunnel writer closed"))?;
                Poll::Ready(Ok(buf.len()))
            }
            Poll::Ready(Err(_)) => {
                Poll::Ready(Err(io::Error::new(io::ErrorKind::BrokenPipe, "tunnel writer closed")))
            }
            Poll::Pending => Poll::Pending,
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.writer)
            .poll_flush(cx)
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "tunnel flush failed"))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.writer)
            .poll_close(cx)
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "tunnel shutdown failed"))
    }
}
