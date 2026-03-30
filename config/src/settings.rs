//! AppSettings - top-level configuration structure
use serde::{Deserialize, Serialize};
use shared::types::Role;

// use crate::manager::Config; // removed - not needed

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Current device role
    pub role: RoleConfig,
    /// Sync behavior
    pub sync: SyncConfig,
    /// History storage
    pub history: HistoryConfig,
    /// PRD tools
    pub prd: crate::settings::PrdConfig,
    /// Network settings
    pub network: NetworkConfig,
    /// Security/encryption
    pub security: SecurityConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleConfig {
    pub mode: Role,
    pub auto_discover: bool,
    pub master_device_id: Option<shared::types::DeviceId>,
    pub hotkey_toggle: String,  // e.g., "Ctrl+Shift+M"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    pub enabled: bool,
    pub auto_push: bool,
    pub auto_pull: bool,
    pub conflict_strategy: ConflictStrategy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ConflictStrategy {
    #[serde(rename = "latest_wins")]
    LatestWins,
    #[serde(rename = "manual")]
    Manual,
    #[serde(rename = "merge")]
    Merge,
    #[serde(rename = "device_priority")]
    DevicePriority(shared::types::DeviceId),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryConfig {
    pub max_items: usize,
    pub enabled: bool,
    pub deduplicate: bool,
    pub dedup_window_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrdConfig {
    pub templates_path: String,
    pub default_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub port: u16,
    pub p2p_enabled: bool,
    pub discovery_enabled: bool,
    pub timeout_seconds: u64,
    pub max_connections: usize,
    pub heartbeat_interval_seconds: u64,
    pub discovery_interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub encryption_enabled: bool,
    pub encryption_key: Option<String>,  // In practice, store in OS keychain
    pub trust_all_devices: bool,         // For LAN-only mode
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            role: RoleConfig {
                mode: Role::Standalone,
                auto_discover: true,
                master_device_id: None,
                hotkey_toggle: "Ctrl+Shift+M".to_string(),
            },
            sync: SyncConfig {
                enabled: true,
                auto_push: true,
                auto_pull: true,
                conflict_strategy: ConflictStrategy::LatestWins,
            },
            history: HistoryConfig {
                max_items: 1000,
                enabled: true,
                deduplicate: true,
                dedup_window_seconds: 300, // 5 minutes
            },
            prd: PrdConfig {
                templates_path: "./templates".to_string(),
                default_tags: vec!["prd".to_string(), "draft".to_string()],
            },
            network: NetworkConfig {
                port: shared::DEFAULT_PORT,
                p2p_enabled: true,
                discovery_enabled: true,
                timeout_seconds: 10,
                max_connections: 20,
                heartbeat_interval_seconds: 30,
                discovery_interval_seconds: 5,
            },
            security: SecurityConfig {
                encryption_enabled: false,
                encryption_key: None,
                trust_all_devices: true,
            },
        }
    }
}
