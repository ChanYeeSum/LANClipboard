//! Application state management

use std::sync::RwLock;
use std::collections::VecDeque;
use shared::types::*;
use tracing::info;
use chrono::{DateTime, Utc};

/// Application settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppSettings {
    /// Auto-start on login
    pub auto_start: bool,
    /// Sync enabled
    pub sync_enabled: bool,
    /// Max history items
    pub max_history: usize,
    /// Theme: "light", "dark", "system"
    pub theme: String,
    /// Hotkey for showing history popup
    pub hotkey_show_history: String,
    /// Hotkey for toggling sync
    pub hotkey_toggle_sync: String,
    /// Listen port
    pub port: u16,
    /// Device name (custom)
    pub device_name: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            sync_enabled: true,
            max_history: 1000,
            theme: "system".to_string(),
            hotkey_show_history: "Ctrl+Shift+V".to_string(),
            hotkey_toggle_sync: "Ctrl+Shift+S".to_string(),
            port: 8765,
            device_name: None,
        }
    }
}

/// History item stored in memory
#[derive(Debug, Clone)]
struct HistoryEntry {
    id: String,
    text: String,
    timestamp: DateTime<Utc>,
}

/// Application state shared between Tauri commands
pub struct AppState {
    /// Local device ID
    device_id: RwLock<DeviceId>,
    /// Device name
    device_name: RwLock<String>,
    /// Current role
    role: RwLock<Role>,
    /// Sync enabled flag
    sync_enabled: RwLock<bool>,
    /// Settings
    settings: RwLock<AppSettings>,
    /// History items (thread-safe)
    history: RwLock<VecDeque<HistoryEntry>>,
    /// Discovered devices
    discovered_devices: RwLock<Vec<DeviceInfo>>,
    /// Connected devices
    connected_devices: RwLock<Vec<DeviceInfo>>,
    /// Server running
    server_running: RwLock<bool>,
    /// Discovery running
    discovery_running: RwLock<bool>,
}

impl AppState {
    /// Create a new app state
    pub fn new() -> Self {
        let device_id = DeviceId::new_v4();
        let device_name = hostname::get()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Unknown Device".to_string());
        
        info!("Device ID: {}", device_id);
        info!("Device Name: {}", device_name);
        
        Self {
            device_id: RwLock::new(device_id),
            device_name: RwLock::new(device_name),
            role: RwLock::new(Role::Standalone),
            sync_enabled: RwLock::new(true),
            settings: RwLock::new(AppSettings::default()),
            history: RwLock::new(VecDeque::with_capacity(1000)),
            discovered_devices: RwLock::new(Vec::new()),
            connected_devices: RwLock::new(Vec::new()),
            server_running: RwLock::new(false),
            discovery_running: RwLock::new(false),
        }
    }
    
    // ==================== Device ====================
    
    /// Get device ID
    pub fn device_id(&self) -> DeviceId {
        self.device_id.read().unwrap().clone()
    }
    
    /// Get device name
    pub fn device_name(&self) -> String {
        self.device_name.read().unwrap().clone()
    }
    
    /// Set device name
    pub fn set_device_name(&self, name: &str) {
        if let Ok(mut n) = self.device_name.write() {
            *n = name.to_string();
        }
    }
    
    /// Get current role
    pub fn role(&self) -> Role {
        self.role.read().unwrap().clone()
    }
    
    /// Set role
    pub fn set_role(&self, new_role: Role) {
        if let Ok(mut role) = self.role.write() {
            *role = new_role;
        }
    }
    
    // ==================== Sync ====================
    
    /// Check if sync is enabled
    pub fn is_sync_enabled(&self) -> bool {
        *self.sync_enabled.read().unwrap()
    }
    
    /// Set sync enabled
    pub fn set_sync_enabled(&self, enabled: bool) {
        if let Ok(mut sync) = self.sync_enabled.write() {
            *sync = enabled;
        }
    }
    
    // ==================== Settings ====================
    
    /// Get settings
    pub fn settings(&self) -> AppSettings {
        self.settings.read().unwrap().clone()
    }
    
    /// Update settings
    pub fn update_settings(&self, new_settings: AppSettings) {
        if let Ok(mut settings) = self.settings.write() {
            *settings = new_settings;
        }
    }
    
    // ==================== History ====================
    
    /// Add item to history
    pub fn add_history_item(&self, text: String) {
        if text.is_empty() {
            return;
        }
        
        if let Ok(mut history) = self.history.write() {
            // Check for duplicates
            if history.iter().any(|h| h.text == text) {
                return;
            }
            
            let max_history = self.settings().max_history;
            
            // Evict old items if at capacity
            while history.len() >= max_history {
                history.pop_front();
            }
            
            history.push_back(HistoryEntry {
                id: uuid::Uuid::new_v4().to_string(),
                text,
                timestamp: Utc::now(),
            });
        }
    }
    
    /// Get history items
    pub fn get_history(&self, limit: usize) -> Vec<crate::commands::HistoryItem> {
        if let Ok(history) = self.history.read() {
            history.iter()
                .rev()
                .take(limit)
                .map(|h| crate::commands::HistoryItem {
                    id: h.id.clone(),
                    text: h.text.clone(),
                    timestamp: h.timestamp.to_rfc3339(),
                })
                .collect()
        } else {
            Vec::new()
        }
    }
    
    /// Delete history item
    pub fn delete_history_item(&self, id: &str) {
        if let Ok(mut history) = self.history.write() {
            history.retain(|h| h.id != id);
        }
    }
    
    /// Clear history
    pub fn clear_history(&self) {
        if let Ok(mut history) = self.history.write() {
            history.clear();
        }
    }
    
    /// Search history
    pub fn search_history(&self, query: &str) -> Vec<crate::commands::HistoryItem> {
        if let Ok(history) = self.history.read() {
            history.iter()
                .rev()
                .filter(|h| h.text.to_lowercase().contains(&query.to_lowercase()))
                .take(100)
                .map(|h| crate::commands::HistoryItem {
                    id: h.id.clone(),
                    text: h.text.clone(),
                    timestamp: h.timestamp.to_rfc3339(),
                })
                .collect()
        } else {
            Vec::new()
        }
    }
    
    /// Is discovery running
    pub fn is_discovery_running(&self) -> bool {
        *self.discovery_running.read().unwrap()
    }
    
    // ==================== Discovery ====================
    
    /// Get discovered devices
    pub fn discovered_devices(&self) -> Vec<DeviceInfo> {
        self.discovered_devices.read().unwrap().clone()
    }
    
    /// Add discovered device
    pub fn add_discovered_device(&self, device: DeviceInfo) {
        if let Ok(mut devices) = self.discovered_devices.write() {
            devices.retain(|d| d.id != device.id);
            devices.push(device);
        }
    }
    
    /// Start discovery
    pub fn start_discovery(&self) {
        if let Ok(mut running) = self.discovery_running.write() {
            *running = true;
        }
    }
    
    /// Stop discovery
    pub fn stop_discovery(&self) {
        if let Ok(mut running) = self.discovery_running.write() {
            *running = false;
        }
    }
    
    // ==================== Connection ====================
    
    /// Get connected devices
    pub fn connected_devices(&self) -> Vec<DeviceInfo> {
        self.connected_devices.read().unwrap().clone()
    }
    
    /// Add connected device
    pub fn add_connected_device(&self, device: DeviceInfo) {
        if let Ok(mut devices) = self.connected_devices.write() {
            devices.push(device);
        }
    }
    
    /// Remove connected device
    pub fn remove_connected_device(&self, device_id: &DeviceId) {
        if let Ok(mut devices) = self.connected_devices.write() {
            devices.retain(|d| d.id != *device_id);
        }
    }
    
    /// Connect to address
    pub fn connect(&self, _addr: std::net::SocketAddr) {
        // Placeholder - would use network module
    }
    
    /// Disconnect from device
    pub fn disconnect(&self, device_id: &DeviceId) {
        self.remove_connected_device(device_id);
    }
    
    // ==================== Server ====================
    
    /// Start server
    pub fn start_server(&self) {
        if let Ok(mut running) = self.server_running.write() {
            *running = true;
        }
    }
    
    /// Stop server
    pub fn stop_server(&self) {
        if let Ok(mut running) = self.server_running.write() {
            *running = false;
        }
    }
    
    /// Is server running
    #[allow(dead_code)]
    pub fn is_server_running(&self) -> bool {
        *self.server_running.read().unwrap()
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
