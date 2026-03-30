//! System tray implementation

use tauri::{
    AppHandle, Manager, Emitter,
    tray::{TrayIcon, TrayIconBuilder},
    menu::{Menu, MenuItem},
    image::Image,
};

/// Setup system tray
pub fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Create menu items
    let show = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
    let sync_enabled = MenuItem::with_id(app, "sync_toggle", "Sync: Enabled", true, None::<&str>)?;
    let discover = MenuItem::with_id(app, "discover", "Discover Devices", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    
    // Build menu
    let menu = Menu::with_items(app, &[
        &show,
        &sync_enabled,
        &discover,
        &settings,
        &quit,
    ])?;
    
    // Create tray icon - use a simple 16x16 RGBA blue square
    let _tray = TrayIconBuilder::new()
        .icon(get_tray_icon())
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            match event.id.as_ref() {
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "sync_toggle" => {
                    tracing::info!("Toggle sync");
                }
                "discover" => {
                    tracing::info!("Start discovery");
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("start-discovery", ());
                    }
                }
                "settings" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        let _ = window.emit("show-settings", ());
                    }
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. } = event {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;
    
    Ok(())
}

/// Get tray icon - simple 16x16 blue square
fn get_tray_icon() -> Image<'static> {
    // Create a 16x16 blue square (RGBA)
    let width = 16u32;
    let height = 16u32;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    
    // Fill with blue color (RGBA: 79, 70, 229, 255) - indigo
    for _ in 0..(width * height) {
        rgba.push(79);   // R
        rgba.push(70);   // G
        rgba.push(229);  // B
        rgba.push(255);  // A
    }
    
    Image::new_owned(rgba, width, height)
}
