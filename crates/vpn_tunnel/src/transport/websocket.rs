use tokio_tungstenite::{connect_async, tungstenite::protocol::Message, WebSocketStream};
use tokio::net::TcpStream;
use futures_util::SinkExt;
use bytes::Bytes;

pub type WsStream = WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// Подключается по WebSocket к удаленному серверу по строковому URL
pub async fn connect_websocket(url_str: &str) -> Result<WsStream, Box<dyn std::error::Error>> {
    let (ws_stream, _response) = connect_async(url_str).await?;
    Ok(ws_stream)
}

/// Отправляет порцию данных через WebSocket в виде бинарного сообщения
pub async fn send_ws_binary(ws_stream: &mut WsStream, data: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let bytes_payload = Bytes::copy_from_slice(data);
    ws_stream.send(Message::Binary(bytes_payload)).await?;
    Ok(())
}