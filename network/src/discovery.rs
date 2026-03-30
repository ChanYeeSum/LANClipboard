//! Device discovery using UDP broadcast
//!
//! Provides simple UDP-based device discovery for local network.
//! Alternative to mDNS when mDNS is not available.

use shared::{types::*, Error, Result};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::{interval, Duration};
use std::sync::Arc;
use tracing::{info, warn, debug};

/// Discovery configuration
#[derive(Debug, Clone)]
pub struct DiscoveryConfig {
    /// Service name to advertise
    pub service_name: String,
    /// UDP port for discovery
    pub port: u16,
    /// Broadcast interval
    pub broadcast_interval: Duration,
    /// Device info to advertise
    pub device_info: DeviceInfo,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            service_name: "lanclipboard".to_string(),
            port: 8766,
            broadcast_interval: Duration::from_secs(5),
            device_info: DeviceInfo {
                id: DeviceId::new_v4(),
                name: "Unknown".to_string(),
                platform: Platform::Windows,
                address: "0.0.0.0:8765".parse().unwrap(),
                capabilities: Capabilities::new("0.1.0"),
                last_seen: chrono::Utc::now(),
            },
        }
    }
}

/// Service announcement from discovered device
#[derive(Debug, Clone)]
pub struct ServiceAnnouncement {
    /// Service name
    pub name: String,
    /// Device addresses
    pub addresses: Vec<std::net::IpAddr>,
    /// Service port
    pub port: u16,
    /// Device info
    pub device_info: DeviceInfo,
}

/// Discovery manager
pub struct Discovery {
    config: DiscoveryConfig,
    socket: Option<Arc<UdpSocket>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl Discovery {
    /// Create a new discovery manager
    pub fn new(config: DiscoveryConfig) -> Result<Self> {
        Ok(Self {
            config,
            socket: None,
            shutdown_tx: None,
        })
    }

    /// Start advertising this device and listening for others
    pub async fn start(&mut self, discovered_tx: mpsc::Sender<ServiceAnnouncement>) -> Result<()> {
        // Bind UDP socket
        let socket = UdpSocket::bind(format!("0.0.0.0:{}", self.config.port))
            .await
            .map_err(|e| Error::Network(format!("Failed to bind discovery socket: {}", e)))?;
        
        // Enable broadcast
        socket.set_broadcast(true)
            .map_err(|e| Error::Network(format!("Failed to enable broadcast: {}", e)))?;
        
        let socket = Arc::new(socket);
        self.socket = Some(Arc::clone(&socket));

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx);

        let config = self.config.clone();
        let _config_for_listen = config.clone();
        let local_device_id = config.device_info.id;
        let socket_clone = Arc::clone(&socket);
        let socket_for_listen = Arc::clone(&socket);

        // Spawn broadcast task
        tokio::spawn(async move {
            let mut broadcast_interval = interval(config.broadcast_interval);
            let announce_msg = Self::create_announcement(&config);
            let broadcast_addr = format!("255.255.255.255:{}", config.port);

            loop {
                tokio::select! {
                    _ = broadcast_interval.tick() => {
                        if let Err(e) = socket_clone.send_to(&announce_msg, &broadcast_addr).await {
                            warn!("Broadcast failed: {}", e);
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        debug!("Discovery broadcast stopped");
                        break;
                    }
                }
            }
        });

        // Spawn listen task
        tokio::spawn(async move {
            let mut buf = vec![0u8; 65507]; // Max UDP payload

            loop {
                match socket_for_listen.recv_from(&mut buf).await {
                    Ok((len, addr)) => {
                        if let Ok(announcement) = Self::parse_announcement(&buf[..len]) {
                            // Skip our own announcements
                            if announcement.device_info.id != local_device_id {
                                info!("Discovered device: {} at {}", announcement.name, addr);
                                if discovered_tx.send(announcement).await.is_err() {
                                    debug!("Discovery channel closed");
                                    break;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn!("Discovery receive error: {}", e);
                    }
                }
            }
        });

        info!("Discovery started on port {}", self.config.port);
        Ok(())
    }

    /// Stop discovery
    pub async fn stop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
        self.socket = None;
        info!("Discovery stopped");
    }

    /// Create announcement message
    fn create_announcement(config: &DiscoveryConfig) -> Vec<u8> {
        let announcement = serde_json::json!({
            "type": "lanclipboard-announce",
            "version": 1,
            "service": config.service_name,
            "device": {
                "id": config.device_info.id.to_string(),
                "name": config.device_info.name,
                "platform": config.device_info.platform.as_str(),
                "port": config.device_info.address.port(),
                "capabilities": {
                    "supports_images": config.device_info.capabilities.supports_images,
                    "supports_input_injection": config.device_info.capabilities.supports_input_injection,
                    "version": config.device_info.capabilities.version,
                },
            }
        });
        announcement.to_string().into_bytes()
    }

    /// Parse announcement message
    fn parse_announcement(data: &[u8]) -> Result<ServiceAnnouncement> {
        let json: serde_json::Value = serde_json::from_slice(data)
            .map_err(|e| Error::InvalidData(format!("Invalid announcement JSON: {}", e)))?;
        
        // Check message type
        if json["type"] != "lanclipboard-announce" {
            return Err(Error::InvalidData("Not a lanclipboard announcement".into()));
        }

        let device = &json["device"];
        let id_str = device["id"].as_str()
            .ok_or_else(|| Error::InvalidData("Missing device id".into()))?;
        let id = DeviceId::parse_str(id_str)
            .map_err(|e| Error::InvalidData(format!("Invalid device id: {}", e)))?;
        
        let port = device["port"].as_u64().unwrap_or(8765) as u16;
        
        let device_info = DeviceInfo {
            id,
            name: device["name"].as_str().unwrap_or("Unknown").to_string(),
            platform: match device["platform"].as_str() {
                Some("windows") => Platform::Windows,
                Some("macos") => Platform::macOS,
                Some("linux") => Platform::Linux,
                Some("android") => Platform::Android,
                _ => Platform::Windows,
            },
            address: format!("0.0.0.0:{}", port).parse().unwrap(),
            capabilities: Capabilities {
                supports_images: device["capabilities"]["supports_images"].as_bool().unwrap_or(true),
                supports_input_injection: device["capabilities"]["supports_input_injection"].as_bool().unwrap_or(false),
                max_item_size: 10 * 1024 * 1024,
                version: device["capabilities"]["version"].as_str().unwrap_or("0.1.0").to_string(),
            },
            last_seen: chrono::Utc::now(),
        };

        Ok(ServiceAnnouncement {
            name: json["service"].as_str().unwrap_or("lanclipboard").to_string(),
            addresses: vec![], // Will be filled by the receiver
            port,
            device_info,
        })
    }
}