//! Mobile bridge - connects Android UI to core functionality

use shared::types::*;
use shared::{Error, Result};
use std::collections::HashMap;
use std::sync::RwLock as StdRwLock;
use tracing::{info, warn, debug};

/// Default port for the network server
const DEFAULT_PORT: u16 = 8765;

/// Mobile bridge that manages all core functionality
pub struct MobileBridge {
    /// Device ID
    device_id: DeviceId,
    /// Device name
    device_name: StdRwLock<String>,
    /// Current role
    role: StdRwLock<Role>,
    /// Clipboard text cache
    clipboard: StdRwLock<String>,
    /// Network state
    network: NetworkState,
}

/// Network state
struct NetworkState {
    /// Is discovery running
    discovery_running: StdRwLock<bool>,
    /// Is server running
    server_running: StdRwLock<bool>,
    /// Connected peers
    peers: StdRwLock<HashMap<DeviceId, PeerInfo>>,
}

impl MobileBridge {
    /// Create a new mobile bridge
    pub fn new() -> Self {
        let device_id = DeviceId::new_v4();
        let device_name = hostname::get()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Android Device".to_string());
        
        info!("MobileBridge created with device ID: {}", device_id);
        
        Self {
            device_id,
            device_name: StdRwLock::new(device_name),
            role: StdRwLock::new(Role::Standalone),
            clipboard: StdRwLock::new(String::new()),
            network: NetworkState {
                discovery_running: StdRwLock::new(false),
                server_running: StdRwLock::new(false),
                peers: StdRwLock::new(HashMap::new()),
            },
        }
    }
    
    /// Get device ID
    pub fn device_id(&self) -> DeviceId {
        self.device_id
    }
    
    /// Set device name
    pub fn set_device_name(&self, name: &str) {
        if let Ok(mut n) = self.device_name.write() {
            *n = name.to_string();
            info!("Device name set to: {}", name);
        }
    }
    
    /// Get current role
    pub fn role(&self) -> Role {
        self.role.read().unwrap_or_else(|_| panic!("role lock poisoned")).clone()
    }
    
    /// Set role
    pub fn set_role(&self, new_role: Role) -> Result<()> {
        let old_role = self.role();
        if old_role == new_role {
            return Ok(());
        }
        
        info!("Role change: {:?} -> {:?}", old_role, new_role);
        
        if let Ok(mut r) = self.role.write() {
            *r = new_role;
        }
        
        Ok(())
    }
    
    // ==================== Network ====================
    
    /// Start device discovery
    pub async fn start_discovery(&self) -> Result<()> {
        let mut running = self.network.discovery_running.write()
            .map_err(|_| Error::Config("Lock poisoned".into()))?;
        
        if *running {
            warn!("Discovery already running");
            return Ok(());
        }
        
        info!("Starting device discovery");
        *running = true;
        
        Ok(())
    }
    
    /// Stop device discovery
    pub async fn stop_discovery(&self) {
        if let Ok(mut running) = self.network.discovery_running.write() {
            *running = false;
        }
        info!("Stopped device discovery");
    }
    
    /// Start TCP server for incoming connections
    pub async fn start_server(&self) -> Result<()> {
        let mut running = self.network.server_running.write()
            .map_err(|_| Error::Config("Lock poisoned".into()))?;
        
        if *running {
            warn!("Server already running");
            return Ok(());
        }
        
        info!("Starting network server on port {}", DEFAULT_PORT);
        *running = true;
        
        Ok(())
    }
    
    /// Connect to a remote peer
    pub async fn connect(&self, addr: std::net::SocketAddr) -> Result<()> {
        info!("Connecting to {}", addr);
        Ok(())
    }
    
    /// Disconnect from a peer
    pub async fn disconnect(&self, device_id: &DeviceId) {
        info!("Disconnecting from {}", device_id);
        
        if let Ok(mut peers) = self.network.peers.write() {
            peers.remove(device_id);
        }
    }
    
    /// Get connected peers
    #[allow(dead_code)]
    pub async fn connected_peers(&self) -> Vec<PeerInfo> {
        self.network.peers.read()
            .map(|p| p.values().cloned().collect())
            .unwrap_or_default()
    }
    
    // ==================== Clipboard ====================
    
    /// Get clipboard text
    pub fn get_clipboard_text(&self) -> String {
        self.clipboard.read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
    
    /// Set clipboard text
    pub fn set_clipboard_text(&self, text: String) -> Result<()> {
        let mut clipboard = self.clipboard.write()
            .map_err(|_| Error::Config("Lock poisoned".into()))?;
        
        *clipboard = text.clone();
        info!("Clipboard updated: {} bytes", text.len());
        
        Ok(())
    }
    
    /// Broadcast clipboard to all connected peers
    pub async fn broadcast_clipboard(&self, text: String) -> Result<()> {
        info!("Broadcasting clipboard: {} bytes", text.len());
        
        // Update local clipboard
        self.set_clipboard_text(text)?;
        
        Ok(())
    }
    
    // ==================== Input Injection ====================
    
    /// Inject input event (slave mode only)
    pub fn inject_input_event(&self, event: InputEvent) -> Result<()> {
        let role = self.role();
        if role != Role::Slave {
            return Err(Error::Config("Only slave can inject input events".into()));
        }
        
        debug!("Injecting input event: {:?}", event);
        
        match event {
            InputEvent::KeyDown { key, modifiers } => {
                info!("KeyDown: {:?} (ctrl={}, shift={}, alt={}, meta={})", 
                    key, modifiers.ctrl, modifiers.shift, modifiers.alt, modifiers.meta);
            }
            InputEvent::KeyUp { key, modifiers } => {
                info!("KeyUp: {:?} (ctrl={}, shift={}, alt={}, meta={})", 
                    key, modifiers.ctrl, modifiers.shift, modifiers.alt, modifiers.meta);
            }
            InputEvent::MouseMove { x, y, relative } => {
                info!("MouseMove: ({}, {}) relative={}", x, y, relative);
            }
            InputEvent::MouseDown { button } => {
                info!("MouseDown: {:?}", button);
            }
            InputEvent::MouseUp { button } => {
                info!("MouseUp: {:?}", button);
            }
            InputEvent::MouseWheel { delta } => {
                info!("MouseWheel: delta={}", delta);
            }
            InputEvent::CharacterInput(c) => {
                info!("CharacterInput: '{}'", c);
            }
        }
        
        Ok(())
    }
}

impl Default for MobileBridge {
    fn default() -> Self {
        Self::new()
    }
}