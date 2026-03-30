//! Synchronization engine
//!
//! Handles:
//! - Connection to remote peers
//! - Push/pull clipboard items
//! - Conflict resolution
//! - Event loop and message routing

use shared::types::*;
use shared::{Result, ConflictStrategy};  // 显式导入 ConflictStrategy
use tokio::sync::{mpsc, RwLock};
use std::collections::HashMap;
use tracing::{info, debug};

use super::clipboard::ClipboardManager;

pub struct SyncEngine {
    #[allow(dead_code)]
    local_id: DeviceId,
    #[allow(dead_code)]
    clipboard: ClipboardManager,
    config: SyncConfig,
    /// Connected peers
    peers: RwLock<HashMap<DeviceId, PeerConnection>>,
    /// Outgoing message channel
    tx: Option<mpsc::Sender<SyncMessage>>,
    /// Incoming message receiver
    rx: Option<mpsc::Receiver<SyncMessage>>,
}

pub struct SyncConfig {
    pub auto_push: bool,
    pub auto_pull: bool,
    pub conflict_strategy: ConflictStrategy,
}

#[derive(Debug)]
pub struct PeerConnection {
    pub device_id: DeviceId,
    // TODO: network channel
}

impl SyncEngine {
    pub async fn new(
        local_id: DeviceId,
        clipboard: ClipboardManager,
        config: SyncConfig,
    ) -> Result<Self> {
        Ok(Self {
            local_id,
            clipboard,
            config,
            peers: RwLock::new(HashMap::new()),
            tx: None,
            rx: None,
        })
    }

    pub async fn start(&mut self, tx: mpsc::Sender<SyncMessage>, rx: mpsc::Receiver<SyncMessage>) -> Result<()> {
        self.tx = Some(tx);
        self.rx = Some(rx);
        info!("Sync engine started");
        Ok(())
    }

    /// Push a local clipboard item to all connected peers
    pub async fn push(&self, item: ClipboardItem) -> Result<()> {
        if !self.config.auto_push {
            return Ok(());
        }

        let _msg = SyncMessage::PushItem { item };
        let peers = self.peers.read().await;
        // TODO: send to each peer
        debug!("Would push item to {} peers", peers.len());
        Ok(())
    }

    /// Pull new items from remote peers
    pub async fn pull(&self) -> Result<Vec<ClipboardItem>> {
        if !self.config.auto_pull {
            return Ok(vec![]);
        }
        // TODO: send PullRequest, collect responses
        Ok(vec![])
    }

    /// Handle incoming message from network
    pub async fn handle_message(&self, msg: SyncMessage) -> Result<()> {
        match msg {
            SyncMessage::PushItem { item } => {
                self.handle_remote_item(item).await?;
            }
            SyncMessage::InputEvent { event, source, .. } => {
                // Input events bypass clipboard, handled by InputController
                debug!("Received input event from {}: {:?}", source, event);
            }
            _ => {
                debug!("Unhandled message: {:?}", msg);
            }
        }
        Ok(())
    }

    async fn handle_remote_item(&self, _item: ClipboardItem) -> Result<()> {
        // Conflict resolution based on strategy
        let should_store = match self.config.conflict_strategy {
            ConflictStrategy::LatestWins => {
                // Compare timestamps, keep newer
                true // placeholder
            }
            ConflictStrategy::Manual => {
                // Store but mark for manual review
                true
            }
            ConflictStrategy::Merge => {
                // Append to history
                true
            }
            ConflictStrategy::DevicePriority(_) => true,
        };

        if should_store {
            // TODO: call history manager to store item
        }
        Ok(())
    }
}
