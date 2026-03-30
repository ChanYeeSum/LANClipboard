//! Input control for Master-Slave KVM
//!
//! Manages device role (master/slave/standalone) and broadcasts input events.

use shared::types::*;
use shared::{Error, Result};
use std::collections::HashMap;
use tokio::sync::{RwLock, mpsc};
use tracing::{info, warn};


/// Role enum already defined in shared::types::Role

/// Input controller - the brain of KVM system
#[allow(dead_code)]
pub struct InputController {
    /// Local device role
    role: RwLock<Role>,
    /// Device ID of the current master (if this device is a slave)
    master_id: RwLock<Option<DeviceId>>,
    /// List of connected slave devices (if this device is master)
    slaves: RwLock<HashMap<DeviceId, SlaveConnection>>,
    /// Network sender for broadcasting input events
    network_tx: Option<mpsc::Sender<SyncMessage>>,
    /// Hotkey for toggling role
    hotkey: String,
    /// Local input capture (master only)
    capture_handle: Option<tokio::task::JoinHandle<()>>,
}

#[allow(dead_code)]
struct SlaveConnection {
    device_id: DeviceId,
    // Could include last seen, latency, etc.
}

impl InputController {
    pub fn new(hotkey: Option<&str>) -> Self {
        Self {
            role: RwLock::new(Role::Standalone),
            master_id: RwLock::new(None),
            slaves: RwLock::new(HashMap::new()),
            network_tx: None,
            hotkey: hotkey.unwrap_or("Ctrl+Shift+M").to_string(),
            capture_handle: None,
        }
    }

    /// Set network channel for broadcasting input events
    pub fn set_network_sender(&mut self, tx: mpsc::Sender<SyncMessage>) {
        self.network_tx = Some(tx);
    }

    /// Get current role
    pub async fn role(&self) -> Role {
        *self.role.read().await
    }

    /// Set device role
    pub async fn set_role(&self, new_role: Role) -> Result<()> {
        let old_role = *self.role.read().await;
        if old_role == new_role {
            return Ok(());
        }

        info!("Role change: {:?} -> {:?}", old_role, new_role);

        match (old_role, new_role) {
            (Role::Standalone, Role::Master) => self.become_master().await?,
            (Role::Master, Role::Standalone) => self.become_standalone().await,
            (Role::Slave, Role::Master) => self.slave_to_master().await?,
            (Role::Master, Role::Slave) => self.master_to_slave().await,
            _ => {} // other transitions
        }

        *self.role.write().await = new_role;
        Ok(())
    }

    /// Toggle between Master and Slave (if auto-discover enabled)
    pub async fn toggle_role(&self) -> Result<()> {
        let current = *self.role.read().await;
        let new = match current {
            Role::Master => Role::Slave,
            Role::Slave => Role::Master,
            Role::Standalone => Role::Master, // default to Master
        };
        self.set_role(new).await
    }

    async fn become_master(&self) -> Result<()> {
        info!("Becoming Master: starting input capture");
        // TODO: Start capturing local keyboard/mouse events
        // spawn task that reads events and broadcasts to slaves
        Ok(())
    }

    async fn become_standalone(&self) {
        info!("Becoming Standalone: stopping input capture");
        // Stop capture if running
    }

    async fn master_to_slave(&self) {
        warn!("Master -> Slave: releasing control");
        // Stop capture, notify slaves that we're no longer master
    }

    async fn slave_to_master(&self) -> Result<()> {
        info!("Slave -> Master: claiming control");
        // TODO: Notify network that we are now master
        Ok(())
    }

    /// Broadcast input event to all connected slaves (master only)
    pub async fn broadcast_input(&self, event: InputEvent) -> Result<()> {
        let role = *self.role.read().await;
        if role != Role::Master {
            return Err(Error::Config("Only master can broadcast input".into()));
        }

        let tx = self.network_tx.as_ref()
            .ok_or_else(|| Error::Config("Network not initialized".into()))?;

        let msg = SyncMessage::InputEvent {
            event,
            source:DeviceId::new_v4(), // TODO: use actual device ID
            event_id: rand::random(),
        };

        tx.send(msg).await.map_err(|_| Error::Network("Failed to send input event".into()))?;
        Ok(())
    }

    /// Handle incoming input event (slave only)
    pub async fn handle_input_event(&self, event: InputEvent) -> Result<()> {
        let role = *self.role.read().await;
        if role != Role::Slave {
            return Ok(()); // ignore if not slave
        }

        // TODO: Inject input locally using InputInjector from platforms
        warn!("Would inject input event: {:?}", event);
        Ok(())
    }

    /// Add a newly connected slave device
    pub async fn add_slave(&self, device_id: DeviceId, info: PeerInfo) {
        let mut slaves = self.slaves.write().await;
        slaves.insert(device_id, SlaveConnection { device_id });
        info!("Slave device connected: {} ({})", info.name, device_id);
    }

    /// Remove a disconnected slave device
    pub async fn remove_slave(&self, device_id: &DeviceId) {
        let mut slaves = self.slaves.write().await;
        if slaves.remove(device_id).is_some() {
            info!("Slave device disconnected: {}", device_id);
        }
    }
}
