//! Connection management (placeholder)

use shared::Error;
use tokio::net::TcpStream;
use tokio::sync::mpsc;

#[allow(dead_code)]
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    #[allow(dead_code)]
    pub async fn new(_stream: TcpStream) -> Result<(Self, mpsc::Receiver<()>), Error> {
        Ok((Self { stream: _stream }, mpsc::channel(1).1))
    }
}
