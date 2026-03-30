//! Tauri commands exposed to the frontend

use tauri::State;
use std::sync::Arc;
use serde::Serialize;
use shared::types::*;
use crate::state::AppState;
use crate::AppSettings;

/// Error response for frontend
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
}

impl From<shared::Error> for CommandError {
    fn from(err: shared::Error) -> Self {
        Self { message: err.to_string() }
    }
}

impl From<std::io::Error> for CommandError {
    fn from(err: std::io::Error) -> Self {
        Self { message: err.to_string() }
    }
}

/// Result type for commands
pub type CommandResult<T> = std::result::Result<T, CommandError>;

// ==================== Clipboard History Item ====================

/// Clipboard history item for frontend
#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub id: String,
    pub text: String,
    pub timestamp: String,
}

// ==================== Clipboard ====================

/// Get clipboard text
#[tauri::command]
pub fn get_clipboard_text() -> CommandResult<String> {
    #[cfg(target_os = "windows")]
    {
        use lanclipboard_platforms::WindowsClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = WindowsClipboard;
        let text = clipboard.get_text()?;
        Ok(text)
    }
    
    #[cfg(target_os = "macos")]
    {
        use lanclipboard_platforms::MacOSClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = MacOSClipboard;
        let text = clipboard.get_text()?;
        Ok(text)
    }
    
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use lanclipboard_platforms::LinuxClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = LinuxClipboard;
        let text = clipboard.get_text()?;
        Ok(text)
    }
    
    #[cfg(not(any(target_os = "windows", target_os = "macos", all(unix, not(target_os = "macos")))))]
    {
        Ok(String::new())
    }
}

/// Set clipboard text
#[tauri::command]
pub fn set_clipboard_text(state: State<'_, Arc<AppState>>, text: String) -> CommandResult<()> {
    #[cfg(target_os = "windows")]
    {
        use lanclipboard_platforms::WindowsClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = WindowsClipboard;
        clipboard.set_text(&text)?;
        tracing::info!("Set clipboard text: {} bytes", text.len());
    }
    
    #[cfg(target_os = "macos")]
    {
        use lanclipboard_platforms::MacOSClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = MacOSClipboard;
        clipboard.set_text(&text)?;
        tracing::info!("Set clipboard text: {} bytes", text.len());
    }
    
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use lanclipboard_platforms::LinuxClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = LinuxClipboard;
        clipboard.set_text(&text)?;
        tracing::info!("Set clipboard text: {} bytes", text.len());
    }
    
    // Add to history
    state.add_history_item(text);
    
    Ok(())
}

/// Clear clipboard
#[tauri::command]
pub fn clear_clipboard() -> CommandResult<()> {
    #[cfg(target_os = "windows")]
    {
        use lanclipboard_platforms::WindowsClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = WindowsClipboard;
        clipboard.clear()?;
    }
    
    #[cfg(target_os = "macos")]
    {
        use lanclipboard_platforms::MacOSClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = MacOSClipboard;
        clipboard.clear()?;
    }
    
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use lanclipboard_platforms::LinuxClipboard;
        use lanclipboard_core::clipboard::ClipboardProvider;
        
        let clipboard = LinuxClipboard;
        clipboard.clear()?;
    }
    
    Ok(())
}

// ==================== History ====================

/// Get clipboard history
#[tauri::command]
pub fn get_history(state: State<'_, Arc<AppState>>, limit: Option<usize>) -> CommandResult<Vec<HistoryItem>> {
    Ok(state.get_history(limit.unwrap_or(100)))
}

/// Search history
#[tauri::command]
pub fn search_history(state: State<'_, Arc<AppState>>, query: String) -> CommandResult<Vec<HistoryItem>> {
    Ok(state.search_history(&query))
}

/// Delete history item
#[tauri::command]
pub fn delete_history_item(state: State<'_, Arc<AppState>>, id: String) -> CommandResult<()> {
    state.delete_history_item(&id);
    Ok(())
}

/// Clear all history
#[tauri::command]
pub fn clear_history(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.clear_history();
    Ok(())
}

// ==================== Device Info ====================

/// Device info for frontend
#[derive(Debug, Serialize)]
pub struct DeviceInfoResponse {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub version: String,
}

/// Get device info
#[tauri::command]
pub fn get_device_info(state: State<'_, Arc<AppState>>) -> CommandResult<DeviceInfoResponse> {
    Ok(DeviceInfoResponse {
        id: state.device_id().to_string(),
        name: state.device_name(),
        platform: current_platform().as_str().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

// ==================== Sync ====================

/// Sync status response
#[derive(Debug, Serialize)]
pub struct SyncStatus {
    pub enabled: bool,
    pub server_running: bool,
    pub discovery_running: bool,
    pub connected_count: usize,
}

/// Start sync
#[tauri::command]
pub fn start_sync(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.set_sync_enabled(true);
    tracing::info!("Sync started");
    Ok(())
}

/// Stop sync
#[tauri::command]
pub fn stop_sync(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.set_sync_enabled(false);
    tracing::info!("Sync stopped");
    Ok(())
}

/// Get sync status
#[tauri::command]
pub fn get_sync_status(state: State<'_, Arc<AppState>>) -> CommandResult<SyncStatus> {
    Ok(SyncStatus {
        enabled: state.is_sync_enabled(),
        server_running: state.is_server_running(),
        discovery_running: state.is_discovery_running(),
        connected_count: state.connected_devices().len(),
    })
}

// ==================== Settings ====================

/// Get settings
#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> CommandResult<AppSettings> {
    Ok(state.settings())
}

/// Save settings
#[tauri::command]
pub fn save_settings(state: State<'_, Arc<AppState>>, settings: AppSettings) -> CommandResult<()> {
    state.update_settings(settings);
    tracing::info!("Settings saved");
    Ok(())
}

// ==================== Network: Discovery ====================

/// Device for frontend
#[derive(Debug, Serialize)]
pub struct DeviceResponse {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub address: String,
    pub last_seen: String,
    pub connected: bool,
}

/// Discover devices
#[tauri::command]
pub fn discover_devices(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<DeviceResponse>> {
    let discovered = state.discovered_devices();
    let connected_ids: Vec<String> = state.connected_devices().iter().map(|d| d.id.to_string()).collect();
    
    let result: Vec<DeviceResponse> = discovered.into_iter().map(|device| {
        DeviceResponse {
            id: device.id.to_string(),
            name: device.name,
            platform: device.platform.as_str().to_string(),
            address: device.address.to_string(),
            last_seen: device.last_seen.to_rfc3339(),
            connected: connected_ids.contains(&device.id.to_string()),
        }
    }).collect();
    
    Ok(result)
}

/// Start discovery
#[tauri::command]
pub fn start_discovery(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.start_discovery();
    tracing::info!("Discovery started");
    Ok(())
}

/// Stop discovery
#[tauri::command]
pub fn stop_discovery(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.stop_discovery();
    tracing::info!("Discovery stopped");
    Ok(())
}

// ==================== Network: Connection ====================

/// Connect to device
#[tauri::command]
pub fn connect_device(state: State<'_, Arc<AppState>>, address: String) -> CommandResult<()> {
    let addr: std::net::SocketAddr = address.parse()
        .map_err(|e| CommandError { message: format!("Invalid address: {}", e) })?;
    
    state.connect(addr);
    tracing::info!("Connecting to {}", addr);
    Ok(())
}

/// Disconnect from device
#[tauri::command]
pub fn disconnect_device(state: State<'_, Arc<AppState>>, device_id: String) -> CommandResult<()> {
    let id = DeviceId::parse_str(&device_id)
        .map_err(|e| CommandError { message: format!("Invalid device ID: {}", e) })?;
    
    state.disconnect(&id);
    tracing::info!("Disconnected from {}", device_id);
    Ok(())
}

/// Get connected devices
#[tauri::command]
pub fn get_connected_devices(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<DeviceResponse>> {
    let devices = state.connected_devices();
    
    let result: Vec<DeviceResponse> = devices.into_iter().map(|device| {
        DeviceResponse {
            id: device.id.to_string(),
            name: device.name,
            platform: device.platform.as_str().to_string(),
            address: device.address.to_string(),
            last_seen: device.last_seen.to_rfc3339(),
            connected: true,
        }
    }).collect();
    
    Ok(result)
}

/// Start server
#[tauri::command]
pub fn start_server(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.start_server();
    tracing::info!("Server started");
    Ok(())
}

/// Stop server
#[tauri::command]
pub fn stop_server(state: State<'_, Arc<AppState>>) -> CommandResult<()> {
    state.stop_server();
    tracing::info!("Server stopped");
    Ok(())
}

// ==================== Utility ====================

/// Get current platform
fn current_platform() -> Platform {
    #[cfg(target_os = "windows")]
    { Platform::Windows }
    
    #[cfg(target_os = "macos")]
    { Platform::macOS }
    
    #[cfg(target_os = "linux")]
    { Platform::Linux }
    
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    { Platform::Windows }
}