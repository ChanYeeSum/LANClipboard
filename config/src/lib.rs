//! Configuration management
//!
//! Loads/saves user settings from/to JSON file (e.g., ~/.config/lanclipboard/settings.json)
//! Provides global access to runtime configuration.

mod settings;
mod manager;

pub use manager::ConfigManager;
pub use settings::{AppSettings, RoleConfig, SyncConfig, HistoryConfig, ConflictStrategy, NetworkConfig, SecurityConfig, PrdConfig};
