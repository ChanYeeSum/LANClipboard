//! Message protocol and framing
//!
//! Frame format (binary over TCP):
//!
//! ```plaintext
//! +----------------+----------------+----------------+
//! |  magic (2B)    |  version (1B)  |  msg_type (1B) |
//! +----------------+----------------+----------------+
//! |  payload_len (4B, little-endian)                    |
//! +-----------------------------------------------------+
//! |  payload (bytes, bincode)                           |
//! +-----------------------------------------------------+
//! ```
//!
//! - magic: 0xCAFE
//! - version: 0x01
//! - msg_type: corresponds to SyncMessage enum variant
//! - payload_len: max 10MB
//! - payload: serialized SyncMessage

use shared::types::SyncMessage;
use shared::{Error, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const MAGIC: [u8; 2] = [0xCA, 0xFE];
pub const VERSION: u8 = 0x01;
pub const MAX_PAYLOAD: usize = 10 * 1024 * 1024; // 10 MB

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub magic: [u8; 2],
    pub version: u8,
    pub msg_type: u8,
    pub payload_len: u32,
}

impl FrameHeader {
    pub fn new(msg_type: u8, payload_len: u32) -> Self {
        Self {
            magic: MAGIC,
            version: VERSION,
            msg_type,
            payload_len,
        }
    }

    pub fn serialize(&self) -> [u8; 8] {
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&self.magic);
        bytes[2] = self.version;
        bytes[3] = self.msg_type;
        bytes[4..8].copy_from_slice(&self.payload_len.to_le_bytes());
        bytes
    }

    pub fn parse(data: [u8; 8]) -> Result<Self> {
        if data[0..2] != MAGIC {
            return Err(Error::InvalidData("Invalid magic bytes".into()));
        }
        if data[2] != VERSION {
            return Err(Error::InvalidData(format!("Unsupported protocol version: {}", data[2])));
        }
        let payload_len = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        if payload_len as usize > MAX_PAYLOAD {
            return Err(Error::InvalidData(format!("Payload too large: {} bytes", payload_len)));
        }
        Ok(Self {
            magic: MAGIC,
            version: data[2],
            msg_type: data[3],
            payload_len,
        })
    }
}

/// Message type codes for SyncMessage variants
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    Hello = 0x01,
    Welcome = 0x02,
    SetMaster = 0x03,
    PushItem = 0x10,
    PullRequest = 0x11,
    PullResponse = 0x12,
    InputEvent = 0x20,
    InputAck = 0x21,
    Ping = 0x30,
    Pong = 0x31,
    Error = 0x40,
    KeyExchange = 0x50,
}

impl MessageType {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x01 => Some(Self::Hello),
            0x02 => Some(Self::Welcome),
            0x03 => Some(Self::SetMaster),
            0x10 => Some(Self::PushItem),
            0x11 => Some(Self::PullRequest),
            0x12 => Some(Self::PullResponse),
            0x20 => Some(Self::InputEvent),
            0x21 => Some(Self::InputAck),
            0x30 => Some(Self::Ping),
            0x31 => Some(Self::Pong),
            0x40 => Some(Self::Error),
            0x50 => Some(Self::KeyExchange),
            _ => None,
        }
    }
    
    fn from_message(msg: &SyncMessage) -> Self {
        match msg {
            SyncMessage::Hello { .. } => Self::Hello,
            SyncMessage::Welcome { .. } => Self::Welcome,
            SyncMessage::SetMaster { .. } => Self::SetMaster,
            SyncMessage::PushItem { .. } => Self::PushItem,
            SyncMessage::PullRequest { .. } => Self::PullRequest,
            SyncMessage::PullResponse { .. } => Self::PullResponse,
            SyncMessage::InputEvent { .. } => Self::InputEvent,
            SyncMessage::InputAck { .. } => Self::InputAck,
            SyncMessage::Ping => Self::Ping,
            SyncMessage::Pong => Self::Pong,
            SyncMessage::Error { .. } => Self::Error,
            SyncMessage::KeyExchange { .. } => Self::KeyExchange,
        }
    }
}

/// Codec for reading/writing framed messages
pub struct MessageCodec;

impl MessageCodec {
    /// Write a message to the async writer with framing
    pub async fn write<W: AsyncWriteExt + Unpin>(writer: &mut W, msg: &SyncMessage) -> Result<()> {
        // Serialize payload using serde_json
        let payload = serde_json::to_vec(msg)?;
        
        if payload.len() > MAX_PAYLOAD {
            return Err(Error::InvalidData(format!("Payload too large: {} bytes", payload.len())));
        }
        
        let msg_type = MessageType::from_message(msg);
        let header = FrameHeader::new(msg_type as u8, payload.len() as u32);
        
        // Write header
        writer.write_all(&header.serialize()).await?;
        // Write payload
        writer.write_all(&payload).await?;
        writer.flush().await?;
        
        Ok(())
    }

    /// Read a message from the async reader
    pub async fn read<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<SyncMessage> {
        // Read header
        let mut header_buf = [0u8; 8];
        reader.read_exact(&mut header_buf).await?;
        let header = FrameHeader::parse(header_buf)?;
        
        // Validate message type
        let _msg_type = MessageType::from_u8(header.msg_type)
            .ok_or_else(|| Error::InvalidData(format!("Unknown message type: {}", header.msg_type)))?;
        
        // Read payload
        let mut payload = vec![0u8; header.payload_len as usize];
        reader.read_exact(&mut payload).await?;
        
        // Deserialize
        let msg: SyncMessage = serde_json::from_slice(&payload)?;
        Ok(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_header_serialize() {
        let header = FrameHeader::new(1, 42);
        let bytes = header.serialize();
        assert_eq!(bytes[0..2], MAGIC);
        assert_eq!(bytes[2], VERSION);
        assert_eq!(bytes[3], 1);
        assert_eq!(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]), 42);
    }

    #[test]
    fn test_frame_header_parse() {
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&MAGIC);
        bytes[2] = VERSION;
        bytes[3] = 42;
        bytes[4..8].copy_from_slice(&42u32.to_le_bytes());

        let header = FrameHeader::parse(bytes).unwrap();
        assert_eq!(header.magic, MAGIC);
        assert_eq!(header.version, VERSION);
        assert_eq!(header.msg_type, 42);
        assert_eq!(header.payload_len, 42);
    }
    
    #[test]
    fn test_message_type_from_message() {
        use shared::types::{DeviceInfo, Capabilities};
        
        let msg = SyncMessage::Ping;
        assert_eq!(MessageType::from_message(&msg), MessageType::Ping);
        
        let msg = SyncMessage::Pong;
        assert_eq!(MessageType::from_message(&msg), MessageType::Pong);
    }
    
    #[test]
    fn test_invalid_magic() {
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&[0xBA, 0xAD]); // wrong magic
        bytes[2] = VERSION;
        
        let result = FrameHeader::parse(bytes);
        assert!(result.is_err());
    }
    
    #[test]
    fn test_unsupported_version() {
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&MAGIC);
        bytes[2] = 0x99; // wrong version
        
        let result = FrameHeader::parse(bytes);
        assert!(result.is_err());
    }
}
