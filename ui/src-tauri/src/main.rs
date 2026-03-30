//! LanClipboard Tauri Application
//!
//! Main entry point for the desktop UI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use tracing::info;

mod commands;
mod tray;
mod state;

pub use state::AppSettings;
use state::AppState;

fn main() {
    // Initialize logging
    tracing_subscriber::fmt::init();
    
    info!("Starting LanClipboard UI...");

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // Initialize app state
            let state = AppState::new();
            app.manage(state);
            
            // Setup system tray
            tray::setup_tray(app)?;
            
            info!("LanClipboard UI initialized successfully");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Clipboard
            commands::get_clipboard_text,
            commands::set_clipboard_text,
            commands::clear_clipboard,
            // History
            commands::get_history,
            commands::search_history,
            commands::delete_history_item,
            commands::clear_history,
            // Device
            commands::get_device_info,
            // Sync
            commands::start_sync,
            commands::stop_sync,
            commands::get_sync_status,
            // Settings
            commands::get_settings,
            commands::save_settings,
            // Network: Discovery
            commands::discover_devices,
            commands::start_discovery,
            commands::stop_discovery,
            // Network: Connection
            commands::connect_device,
            commands::disconnect_device,
            commands::get_connected_devices,
            commands::start_server,
            commands::stop_server,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}