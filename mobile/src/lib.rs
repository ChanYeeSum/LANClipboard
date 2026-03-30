//! JNI bridge for Android
//!
//! Exports C-compatible functions for Java/Kotlin to call.
//! Provides clipboard sync, device discovery, and network communication.

#![allow(non_snake_case)]

use jni::objects::{JClass, JString};
use jni::sys::{jint, jboolean, jstring, jlong};
use jni::{JNIEnv, JavaVM};
use shared::types::*;
use std::sync::Arc;
use std::sync::OnceLock;
use tracing::{info, warn, error};

mod bridge;
use bridge::MobileBridge;

/// Global runtime for async operations
static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// Global bridge instance
static BRIDGE: OnceLock<Arc<MobileBridge>> = OnceLock::new();

fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Runtime::new().expect("Failed to create tokio runtime")
    })
}

/// Get or initialize the bridge
fn ensure_initialized() -> Option<Arc<MobileBridge>> {
    BRIDGE.get().cloned()
}

// ==================== JNI Lifecycle ====================

#[no_mangle]
pub extern "C" fn JNI_OnLoad(_vm: JavaVM, _: *mut std::ffi::c_void) -> jint {
    // Initialize logging for Android
    #[cfg(target_os = "android")]
    {
        let _ = android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Debug)
                .with_tag("lanclipboard"),
        );
    }
    
    // Initialize runtime
    let _ = runtime();
    
    info!("JNI_OnLoad: Rust library initialized");
    jni::sys::JNI_VERSION_1_6 as jint
}

#[no_mangle]
pub extern "C" fn JNI_OnUnload(_vm: JavaVM, _: *mut std::ffi::c_void) {
    info!("JNI_OnUnload: Rust library unloaded");
}

// ==================== Initialization ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeInit(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    info!("nativeInit: Creating MobileBridge");
    
    let bridge = Arc::new(MobileBridge::new());
    
    if BRIDGE.set(Arc::clone(&bridge)).is_err() {
        warn!("Bridge already initialized");
    }
    
    Arc::into_raw(bridge) as jlong
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeDestroy(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) {
    info!("nativeDestroy: Destroying MobileBridge");
}

// ==================== Device Info ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeGetDeviceId(
    env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jstring {
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => {
            let id = DeviceId::new_v4().to_string();
            return env.new_string(id).unwrap().into_raw();
        }
    };
    
    let id = bridge.device_id().to_string();
    env.new_string(id).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeSetDeviceName(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    name: JString,
) -> jboolean {
    let name: String = match env.get_string(&name) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    if let Some(bridge) = ensure_initialized() {
        bridge.set_device_name(&name);
    }
    
    1
}

// ==================== Role Management ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeGetRole(
    env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jstring {
    let role = if let Some(bridge) = ensure_initialized() {
        bridge.role()
    } else {
        Role::Standalone
    };
    
    let role_str = role.as_str();
    env.new_string(role_str).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeSetRole(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    role: JString,
) -> jboolean {
    let role_str: String = match env.get_string(&role) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    let new_role = match role_str.as_str() {
        "master" => Role::Master,
        "slave" => Role::Slave,
        "standalone" | _ => Role::Standalone,
    };
    
    if let Some(bridge) = ensure_initialized() {
        if let Err(e) = bridge.set_role(new_role) {
            warn!("Failed to set role: {}", e);
            return 0;
        }
    }
    
    1
}

// ==================== Network: Discovery ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeStartDiscovery(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jboolean {
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        if let Err(e) = bridge.start_discovery().await {
            error!("Discovery error: {}", e);
        }
    });
    
    1
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeStopDiscovery(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jboolean {
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        bridge.stop_discovery().await;
    });
    
    1
}

// ==================== Network: Connection ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeConnect(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    address: JString,
) -> jboolean {
    let addr: String = match env.get_string(&address) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    let socket_addr: std::net::SocketAddr = match addr.parse() {
        Ok(a) => a,
        Err(_) => return 0,
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        if let Err(e) = bridge.connect(socket_addr).await {
            error!("Connection error: {}", e);
        }
    });
    
    1
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeDisconnect(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    device_id: JString,
) -> jboolean {
    let id_str: String = match env.get_string(&device_id) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    let id = match DeviceId::parse_str(&id_str) {
        Ok(id) => id,
        Err(_) => return 0,
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        bridge.disconnect(&id).await;
    });
    
    1
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeStartServer(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jboolean {
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        if let Err(e) = bridge.start_server().await {
            error!("Server error: {}", e);
        }
    });
    
    1
}

// ==================== Clipboard ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeGetText(
    env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
) -> jstring {
    let text = if let Some(bridge) = ensure_initialized() {
        bridge.get_clipboard_text()
    } else {
        String::new()
    };
    
    env.new_string(&text).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeSetText(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    text: JString,
) -> jboolean {
    let text: String = match env.get_string(&text) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    if let Err(e) = bridge.set_clipboard_text(text) {
        warn!("Failed to set clipboard: {}", e);
        return 0;
    }
    
    1
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeBroadcastClipboard(
    mut env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    text: JString,
) -> jboolean {
    let text: String = match env.get_string(&text) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    runtime().spawn(async move {
        if let Err(e) = bridge.broadcast_clipboard(text).await {
            error!("Broadcast error: {}", e);
        }
    });
    
    1
}

// ==================== Input Injection (Slave mode) ====================

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeInjectKeyEvent(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    key_code: jint,
    pressed: jboolean,
    ctrl: jboolean,
    shift: jboolean,
    alt: jboolean,
    meta: jboolean,
) -> jboolean {
    let key = match key_code_to_keycode(key_code as u32) {
        Some(k) => k,
        None => return 0,
    };
    
    let modifiers = Modifiers {
        ctrl: ctrl != 0,
        shift: shift != 0,
        alt: alt != 0,
        meta: meta != 0,
    };
    
    let event = if pressed != 0 {
        InputEvent::KeyDown { key, modifiers }
    } else {
        InputEvent::KeyUp { key, modifiers }
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    if let Err(e) = bridge.inject_input_event(event) {
        warn!("Input injection failed: {}", e);
        return 0;
    }
    
    1
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_nativeInjectMouseEvent(
    _env: JNIEnv,
    _class: JClass,
    _ptr: jlong,
    event_type: jint,
    x: jint,
    y: jint,
    button: jint,
    delta: jint,
) -> jboolean {
    let event = match event_type {
        0 => InputEvent::MouseMove { x, y, relative: false },
        1 => InputEvent::MouseMove { x, y, relative: true },
        2 => InputEvent::MouseDown { button: button_to_mouse_button(button as u32) },
        3 => InputEvent::MouseUp { button: button_to_mouse_button(button as u32) },
        4 => InputEvent::MouseWheel { delta },
        _ => return 0,
    };
    
    let bridge = match ensure_initialized() {
        Some(b) => b,
        None => return 0,
    };
    
    if let Err(e) = bridge.inject_input_event(event) {
        warn!("Input injection failed: {}", e);
        return 0;
    }
    
    1
}

// ==================== Utility Functions ====================

/// Convert Android KeyEvent keycode to platform-independent KeyCode
fn key_code_to_keycode(android_code: u32) -> Option<KeyCode> {
    match android_code {
        29 => Some(KeyCode::A),
        30 => Some(KeyCode::B),
        31 => Some(KeyCode::C),
        32 => Some(KeyCode::D),
        33 => Some(KeyCode::E),
        34 => Some(KeyCode::F),
        35 => Some(KeyCode::G),
        36 => Some(KeyCode::H),
        37 => Some(KeyCode::I),
        38 => Some(KeyCode::J),
        39 => Some(KeyCode::K),
        40 => Some(KeyCode::L),
        41 => Some(KeyCode::M),
        42 => Some(KeyCode::N),
        43 => Some(KeyCode::O),
        44 => Some(KeyCode::P),
        45 => Some(KeyCode::Q),
        46 => Some(KeyCode::R),
        47 => Some(KeyCode::S),
        48 => Some(KeyCode::T),
        49 => Some(KeyCode::U),
        50 => Some(KeyCode::V),
        51 => Some(KeyCode::W),
        52 => Some(KeyCode::X),
        53 => Some(KeyCode::Y),
        54 => Some(KeyCode::Z),
        7 => Some(KeyCode::D0),
        8 => Some(KeyCode::D1),
        9 => Some(KeyCode::D2),
        10 => Some(KeyCode::D3),
        11 => Some(KeyCode::D4),
        12 => Some(KeyCode::D5),
        13 => Some(KeyCode::D6),
        14 => Some(KeyCode::D7),
        15 => Some(KeyCode::D8),
        16 => Some(KeyCode::D9),
        66 => Some(KeyCode::Enter),
        67 => Some(KeyCode::Backspace),
        62 => Some(KeyCode::Space),
        61 => Some(KeyCode::Tab),
        111 => Some(KeyCode::Escape),
        19 => Some(KeyCode::ArrowUp),
        20 => Some(KeyCode::ArrowDown),
        21 => Some(KeyCode::ArrowLeft),
        22 => Some(KeyCode::ArrowRight),
        113 => Some(KeyCode::Control),
        114 => Some(KeyCode::Control),
        59 => Some(KeyCode::Shift),
        60 => Some(KeyCode::Shift),
        57 => Some(KeyCode::Alt),
        58 => Some(KeyCode::Alt),
        82 => Some(KeyCode::Meta),
        _ => None,
    }
}

/// Convert button number to MouseButton
fn button_to_mouse_button(button: u32) -> MouseButton {
    match button {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        2 => MouseButton::Middle,
        3 => MouseButton::Backward,
        4 => MouseButton::Forward,
        _ => MouseButton::Left,
    }
}
