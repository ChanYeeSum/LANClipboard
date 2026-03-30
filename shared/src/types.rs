//! Core data types used across all modules

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Device identifier (UUID v4)
pub type DeviceId = Uuid;

/// Item identifier (UUID v4)
pub type ItemId = Uuid;

/// Socket address for P2P connections
pub type DeviceAddr = std::net::SocketAddr;

/// ---------- Platform ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum Platform {
    Windows = 0,
    macOS = 1,
    Linux = 2,
    Android = 3,
}

impl Platform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::macOS => "macos",
            Self::Linux => "linux",
            Self::Android => "android",
        }
    }
}

/// ---------- Role ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Role {
    Master = 0,
    Slave = 1,
    Standalone = 2,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::Slave => "slave",
            Self::Standalone => "standalone",
        }
    }
}

/// ---------- Capabilities ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    /// Supports image clipboard items
    pub supports_images: bool,
    /// Supports input injection (KVM)
    pub supports_input_injection: bool,
    /// Max item size in bytes (0 = unlimited)
    pub max_item_size: usize,
    /// App version string
    pub version: String,
}

impl Capabilities {
    pub fn new(version: &str) -> Self {
        Self {
            supports_images: true,
            supports_input_injection: false, // default: disabled
            max_item_size: 10 * 1024 * 1024, // 10 MB
            version: version.to_string(),
        }
    }
}

/// ---------- Device Info ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// Unique device ID
    pub id: DeviceId,
    /// User-provided device name
    pub name: String,
    /// Operating system platform
    pub platform: Platform,
    /// Network address for P2P connection
    pub address: DeviceAddr,
    /// Device capabilities
    pub capabilities: Capabilities,
    /// Last time this device was seen (UTC)
    pub last_seen: DateTime<Utc>,
}

/// Alias for DeviceInfo (used in network layer)
pub type PeerInfo = DeviceInfo;

/// ---------- Clipboard Content Type ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ContentType {
    Text = 0,
    Image = 1,
    Html = 2,
}

/// ---------- Clipboard Item ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    /// Unique item ID
    pub id: ItemId,
    /// Content type
    pub content_type: ContentType,
    /// Text content (if ContentType::Text)
    pub text: Option<String>,
    /// Image data (if ContentType::Image)
    pub image: Option<ImageData>,
    /// HTML content (if ContentType::Html)
    pub html: Option<String>,
    /// Source application name (optional)
    pub source_app: Option<String>,
    /// Creation timestamp (UTC)
    pub timestamp: DateTime<Utc>,
    /// Originating device ID
    pub device_id: DeviceId,
    /// User tags for organization
    pub tags: Vec<Tag>,
    /// Additional metadata (key-value pairs)
    pub metadata: std::collections::HashMap<String, String>,
}

/// ---------- Image Data ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageData {
    /// Image format (e.g., "png", "jpeg")
    pub format: String,
    /// Image width in pixels
    pub width: u32,
    /// Image height in pixels
    pub height: u32,
    /// Raw image bytes (RGBA/RGB)
    pub data: Vec<u8>,
}

/// ---------- Tag ----------
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Tag(pub String);

impl Tag {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

/// ---------- Input Event (Master-Slave KVM) ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputEvent {
    KeyDown {
        key: KeyCode,
        modifiers: Modifiers,
    },
    KeyUp {
        key: KeyCode,
        modifiers: Modifiers,
    },
    MouseMove {
        x: i32,
        y: i32,
        relative: bool,
    },
    MouseDown {
        button: MouseButton,
    },
    MouseUp {
        button: MouseButton,
    },
    MouseWheel {
        delta: i32, // positive = scroll up, negative = scroll down
    },
    CharacterInput(char),
}

/// ---------- Key Code (Platform-independent) ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    // Letter keys
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    // Number keys
    D0, D1, D2, D3, D4, D5, D6, D7, D8, D9,
    // Function keys
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    // Navigation
    Escape, Enter, Space, Tab, Backspace, Delete,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Home, End, PageUp, PageDown, Insert,
    // Modifiers (these are also keys)
    Control, Shift, Alt, Meta,
    // Lock keys
    CapsLock, NumLock, ScrollLock,
}

/// ---------- Modifier State ----------
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool, // Windows key / Command key
}

impl Default for Modifiers {
    fn default() -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }
}

/// ---------- Mouse Button ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Backward,
    Forward,
}

/// ---------- Sync Message (Network Protocol) ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMessage {
    // Handshake
    Hello {
        device: DeviceInfo,
        capabilities: Capabilities,
    },
    Welcome {
        device: DeviceInfo,
    },
    SetMaster {
        master_id: DeviceId,
    },

    // Data sync
    PushItem {
        item: ClipboardItem,
    },
    PullRequest {
        last_sync: DateTime<Utc>,
    },
    PullResponse {
        items: Vec<ClipboardItem>,
    },

    // Input control (Master-Slave)
    InputEvent {
        event: InputEvent,
        source: DeviceId,
        event_id: u64, // monotonically increasing per source
    },
    InputAck {
        event_id: u64,
    },

    // Control
    Ping,
    Pong,
    Error {
        code: i32,
        message: String,
    },

    // Optional encryption negotiation
    KeyExchange {
        key: Vec<u8>,
    },
}

/// ---------- Conflict Strategy ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictStrategy {
    LatestWins,
    Manual,
    Merge,
    DevicePriority(DeviceId),
}

/// ---------- Error Types ----------
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialize(#[from] serde_json::Error),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Network error: {0}")]
    Network(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(String),

    #[error("Invalid data: {0}")]
    InvalidData(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// ---------- Constants ----------
pub const MAGIC_BYTES: [u8; 2] = [0xCA, 0xFE];
pub const PROTOCOL_VERSION: u8 = 0x01;
pub const DEFAULT_PORT: u16 = 8765;
pub const MAX_PAYLOAD_SIZE: usize = 10 * 1024 * 1024; // 10 MB
pub const HEARTBEAT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);
pub const DISCOVERY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// mDNS service type for device discovery
pub const MDNS_SERVICE_TYPE: &str = "_lanclipboard._tcp";
