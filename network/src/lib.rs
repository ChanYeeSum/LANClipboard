//! P2P networking layer with mDNS device discovery
//!
//! Provides:
//! - TCP server/client for direct device-to-device communication
//! - mDNS service discovery on local network
//! - Message framing and routing
//! - Connection management and heartbeats

mod protocol;
mod p2p;
mod discovery;
mod connection;

pub use protocol::MessageCodec;
pub use p2p::{Network, NetworkConfig, PeerConnection, NetworkEvent};
pub use discovery::{Discovery, DiscoveryConfig, ServiceAnnouncement};
