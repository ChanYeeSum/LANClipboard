//! P2P connection management
//!
//! Provides TCP-based peer-to-peer networking for clipboard sync.
//! Each device can act as both server (accept connections) and client (connect to others).

use shared::{types::*, Error, Result};
use tokio::sync::mpsc;
use tokio::net::{TcpListener, TcpStream};
use std::collections::HashMap;
use std::time::Duration;
use std::sync::Arc;
use tracing::{info, warn, debug, error};

use crate::protocol::MessageCodec;

/// Network configuration
#[derive(Debug, Clone)]
pub struct NetworkConfig {
    /// Local device ID
    pub local_id: DeviceId,
    /// Local device name
    pub local_name: String,
    /// TCP port for listening
    pub port: u16,
    /// Maximum concurrent connections
    pub max_connections: usize,
    /// Heartbeat interval
    pub heartbeat_interval: Duration,
    /// Connection timeout
    pub connect_timeout: Duration,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            local_id: DeviceId::new_v4(),
            local_name: hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "Unknown".to_string()),
            port: 8765,
            max_connections: 20,
            heartbeat_interval: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
        }
    }
}

/// Active peer connection
#[derive(Debug)]
pub struct PeerConnection {
    /// Peer device ID
    pub id: DeviceId,
    /// Peer info
    pub info: PeerInfo,
    /// Last activity timestamp
    pub last_active: std::time::Instant,
    /// Message sender for this peer
    tx: mpsc::Sender<SyncMessage>,
}

/// Network events sent to application layer
#[derive(Debug, Clone)]
pub enum NetworkEvent {
    /// New peer connected
    PeerConnected(PeerInfo),
    /// Peer disconnected
    PeerDisconnected(DeviceId),
    /// Message received from peer
    MessageReceived(DeviceId, SyncMessage),
    /// Connection error
    ConnectionError(DeviceId, String),
    /// Peer list updated (from discovery)
    PeersDiscovered(Vec<PeerInfo>),
}

/// Main network manager
pub struct Network {
    /// Configuration
    config: NetworkConfig,
    /// Connected peers
    peers: Arc<tokio::sync::RwLock<HashMap<DeviceId, PeerConnection>>>,
    /// Event sender to application
    event_tx: mpsc::Sender<NetworkEvent>,
    /// Shutdown signal
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl Network {
    /// Create a new network manager
    pub async fn new(config: NetworkConfig, event_tx: mpsc::Sender<NetworkEvent>) -> Result<Self> {
        Ok(Self {
            config,
            peers: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
            event_tx,
            shutdown_tx: None,
        })
    }

    /// Start the network: listen for incoming connections
    pub async fn start(&mut self) -> Result<()> {
        let addr = format!("0.0.0.0:{}", self.config.port);
        let listener = TcpListener::bind(&addr)
            .await
            .map_err(|e| Error::Network(format!("Failed to bind {}: {}", addr, e)))?;
        
        info!("Network listening on {}", addr);

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx);

        let peers = Arc::clone(&self.peers);
        let event_tx = self.event_tx.clone();
        let local_id = self.config.local_id;
        let local_name = self.config.local_name.clone();
        let max_conn = self.config.max_connections;

        // Spawn accept loop
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    accept_result = listener.accept() => {
                        match accept_result {
                            Ok((stream, addr)) => {
                                let peer_count = peers.read().await.len();
                                if peer_count >= max_conn {
                                    warn!("Max connections reached, rejecting {}", addr);
                                    continue;
                                }

                                info!("Incoming connection from {}", addr);
                                let peers_clone = Arc::clone(&peers);
                                let event_tx_clone = event_tx.clone();
                                let local_id_clone = local_id;
                                let local_name_clone = local_name.clone();

                                tokio::spawn(async move {
                                    if let Err(e) = Self::handle_connection(
                                        stream,
                                        peers_clone,
                                        event_tx_clone,
                                        local_id_clone,
                                        local_name_clone,
                                    ).await {
                                        error!("Connection error: {}", e);
                                    }
                                });
                            }
                            Err(e) => {
                                warn!("Accept error: {}", e);
                            }
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        info!("Network shutdown requested");
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    /// Connect to a remote peer
    pub async fn connect(&self, addr: std::net::SocketAddr) -> Result<()> {
        info!("Connecting to {}", addr);
        
        let stream = tokio::time::timeout(
            self.config.connect_timeout,
            TcpStream::connect(addr)
        )
        .await
        .map_err(|_| Error::Network(format!("Connection timeout to {}", addr)))?
        .map_err(|e| Error::Network(format!("Failed to connect to {}: {}", addr, e)))?;

        // Send Hello message
        let hello = SyncMessage::Hello {
            device: DeviceInfo {
                id: self.config.local_id,
                name: self.config.local_name.clone(),
                platform: Platform::Windows, // TODO: detect
                address: addr,
                capabilities: Capabilities::new(env!("CARGO_PKG_VERSION")),
                last_seen: chrono::Utc::now(),
            },
            capabilities: Capabilities::new(env!("CARGO_PKG_VERSION")),
        };

        let mut stream = stream;
        MessageCodec::write(&mut stream, &hello).await?;

        // Wait for Welcome
        let welcome = MessageCodec::read(&mut stream).await?;
        let peer_info = match welcome {
            SyncMessage::Welcome { device } => device,
            other => return Err(Error::Network(format!("Expected Welcome, got {:?}", other))),
        };

        info!("Connected to {} ({})", peer_info.name, peer_info.id);

        // Setup peer connection
        let (tx, rx) = mpsc::channel(100);
        let peer_conn = PeerConnection {
            id: peer_info.id,
            info: peer_info.clone(),
            last_active: std::time::Instant::now(),
            tx,
        };

        self.peers.write().await.insert(peer_info.id, peer_conn);
        
        let _ = self.event_tx.send(NetworkEvent::PeerConnected(peer_info.clone())).await;

        // Start message loop for this connection
        let peers = Arc::clone(&self.peers);
        let event_tx = self.event_tx.clone();
        tokio::spawn(async move {
            Self::message_loop(stream, peer_info.id, peers, event_tx, rx).await;
        });

        Ok(())
    }

    /// Broadcast message to all connected peers
    pub async fn broadcast(&self, msg: SyncMessage) -> Result<()> {
        let peers = self.peers.read().await;
        for (_, peer) in peers.iter() {
            if peer.tx.send(msg.clone()).await.is_err() {
                warn!("Failed to send to peer {}", peer.id);
            }
        }
        Ok(())
    }

    /// Send message to a specific peer
    pub async fn send_to(&self, peer_id: &DeviceId, msg: SyncMessage) -> Result<()> {
        let peers = self.peers.read().await;
        if let Some(peer) = peers.get(peer_id) {
            peer.tx.send(msg).await
                .map_err(|_| Error::Network(format!("Failed to send to peer {}", peer_id)))?;
        } else {
            return Err(Error::Network(format!("Peer {} not found", peer_id)));
        }
        Ok(())
    }

    /// Disconnect a peer
    pub async fn disconnect(&mut self, peer_id: &DeviceId) {
        let mut peers = self.peers.write().await;
        if peers.remove(peer_id).is_some() {
            info!("Disconnected from peer {}", peer_id);
            let _ = self.event_tx.send(NetworkEvent::PeerDisconnected(*peer_id)).await;
        }
    }

    /// Get list of connected peers
    pub async fn connected_peers(&self) -> Vec<PeerInfo> {
        self.peers.read().await.values().map(|p| p.info.clone()).collect()
    }

    /// Shutdown the network
    pub async fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
        // Close all peer connections
        self.peers.write().await.clear();
        info!("Network shutdown complete");
    }

    /// Handle incoming connection
    async fn handle_connection(
        mut stream: TcpStream,
        peers: Arc<tokio::sync::RwLock<HashMap<DeviceId, PeerConnection>>>,
        event_tx: mpsc::Sender<NetworkEvent>,
        local_id: DeviceId,
        local_name: String,
    ) -> Result<()> {
        // Read Hello
        let hello = MessageCodec::read(&mut stream).await?;
        let peer_info = match hello {
            SyncMessage::Hello { device, .. } => device,
            other => return Err(Error::Network(format!("Expected Hello, got {:?}", other))),
        };

        info!("Peer {} connected from {}", peer_info.name, peer_info.address);

        // Send Welcome
        let welcome = SyncMessage::Welcome {
            device: DeviceInfo {
                id: local_id,
                name: local_name,
                platform: Platform::Windows, // TODO: detect
                address: peer_info.address,
                capabilities: Capabilities::new(env!("CARGO_PKG_VERSION")),
                last_seen: chrono::Utc::now(),
            },
        };
        MessageCodec::write(&mut stream, &welcome).await?;

        // Setup peer connection
        let (tx, rx) = mpsc::channel(100);
        let peer_conn = PeerConnection {
            id: peer_info.id,
            info: peer_info.clone(),
            last_active: std::time::Instant::now(),
            tx,
        };

        peers.write().await.insert(peer_info.id, peer_conn);
        let _ = event_tx.send(NetworkEvent::PeerConnected(peer_info.clone())).await;

        // Message loop
        Self::message_loop(stream, peer_info.id, peers, event_tx, rx).await;

        Ok(())
    }

    /// Message handling loop for a peer connection
    async fn message_loop(
        mut stream: TcpStream,
        peer_id: DeviceId,
        peers: Arc<tokio::sync::RwLock<HashMap<DeviceId, PeerConnection>>>,
        event_tx: mpsc::Sender<NetworkEvent>,
        mut outgoing_rx: mpsc::Receiver<SyncMessage>,
    ) {
        loop {
            tokio::select! {
                // Incoming messages
                read_result = MessageCodec::read(&mut stream) => {
                    match read_result {
                        Ok(msg) => {
                            // Update last active
                            if let Some(peer) = peers.write().await.get_mut(&peer_id) {
                                peer.last_active = std::time::Instant::now();
                            }
                            
                            // Forward to application
                            if event_tx.send(NetworkEvent::MessageReceived(peer_id, msg)).await.is_err() {
                                debug!("Event channel closed");
                                break;
                            }
                        }
                        Err(e) => {
                            warn!("Read error from peer {}: {}", peer_id, e);
                            break;
                        }
                    }
                }
                // Outgoing messages
                Some(msg) = outgoing_rx.recv() => {
                    if let Err(e) = MessageCodec::write(&mut stream, &msg).await {
                        warn!("Write error to peer {}: {}", peer_id, e);
                        break;
                    }
                }
            }
        }

        // Cleanup on disconnect
        peers.write().await.remove(&peer_id);
        let _ = event_tx.send(NetworkEvent::PeerDisconnected(peer_id)).await;
        info!("Peer {} disconnected", peer_id);
    }
}