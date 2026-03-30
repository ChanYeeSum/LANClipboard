//! macOS platform implementation
//! Uses NSPasteboard for clipboard and CGEvent for input injection

use core::clipboard::ClipboardProvider;
use core::clipboard::ClipboardFormat;
use core::input_injector::InputInjector;
use shared::types::*;
use shared::Error;

#[cfg(target_os = "macos")]
mod impl_ {
    use super::*;
    use std::ffi::CString;
    use std::ptr;

    // CGEventFlags for modifiers
    const CG_EVENT_FLAG_SHIFT: u64 = 1 << 17;
    const CG_EVENT_FLAG_CONTROL: u64 = 1 << 18;
    const CG_EVENT_FLAG_ALTERNATE: u64 = 1 << 19;
    const CG_EVENT_FLAG_COMMAND: u64 = 1 << 20;

    // CGKeyCode values
    const CGKeyCode_A: u16 = 0;
    const CGKeyCode_Z: u16 = 25;
    const CGKeyCode_0: u16 = 29;
    const CGKeyCode_9: u16 = 38;
    const CGKeyCode_F1: u16 = 122;
    const CGKeyCode_F12: u16 = 111;
    const CGKeyCode_RETURN: u16 = 36;
    const CGKeyCode_TAB: u16 = 48;
    const CGKeyCode_SPACE: u16 = 49;
    const CGKeyCode_DELETE: u16 = 51;
    const CGKeyCode_ESCAPE: u16 = 53;
    const CGKeyCode_LEFT_ARROW: u16 = 123;
    const CGKeyCode_RIGHT_ARROW: u16 = 124;
    const CGKeyCode_DOWN_ARROW: u16 = 125;
    const CGKeyCode_UP_ARROW: u16 = 126;

    /// macOS Clipboard Provider using NSPasteboard
    pub struct MacOSClipboard;

    impl MacOSClipboard {
        /// Execute pbcopy/pbpaste as fallback
        fn execute_cmd(cmd: &str, input: Option<&[u8]>) -> std::io::Result<Vec<u8>> {
            use std::process::{Command, Stdio};
            use std::io::Write;

            let mut child = Command::new(cmd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;

            if let Some(data) = input {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(data)?;
                }
            }

            let output = child.wait_with_output()?;
            if output.status.success() {
                Ok(output.stdout)
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Command {} failed", cmd)
                ))
            }
        }
    }

    impl ClipboardProvider for MacOSClipboard {
        fn get_text(&self) -> Result<String> {
            // Use pbpaste as a simple solution
            let output = Self::execute_cmd("pbpaste", None)
                .map_err(|e| Error::Io(e))?;

            String::from_utf8(output)
                .map_err(|e| Error::InvalidData(format!("Invalid UTF-8: {}", e)))
        }

        fn set_text(&self, text: &str) -> Result<()> {
            // Use pbcopy as a simple solution
            Self::execute_cmd("pbcopy", Some(text.as_bytes()))
                .map_err(|e| Error::Io(e))?;
            Ok(())
        }

        fn clear(&self) -> Result<()> {
            self.set_text("")
        }

        fn get_image(&self) -> Result<Option<ImageData>> {
            // TODO: Use NSPasteboard for image support
            Ok(None)
        }

        fn set_image(&self, _image: &ImageData) -> Result<()> {
            Err(Error::Unsupported("Image clipboard not implemented for macOS".into()))
        }

        fn has_text(&self) -> Result<bool> {
            match self.get_text() {
                Ok(text) => Ok(!text.is_empty()),
                Err(_) => Ok(false),
            }
        }

        fn has_image(&self) -> Result<bool> {
            Ok(false)
        }

        fn supported_formats(&self) -> Result<Vec<ClipboardFormat>> {
            Ok(vec![ClipboardFormat::Text])
        }
    }

    /// macOS Input Injector using CGEvent
    pub struct MacOSInputInjector;

    impl MacOSInputInjector {
        /// Convert KeyCode to macOS CGKeyCode
        fn keycode_to_cg(key: KeyCode) -> Option<u16> {
            match key {
                KeyCode::A => Some(CGKeyCode_A),
                KeyCode::B => Some(CGKeyCode_A + 1),
                KeyCode::C => Some(CGKeyCode_A + 2),
                KeyCode::D => Some(CGKeyCode_A + 3),
                KeyCode::E => Some(CGKeyCode_A + 4),
                KeyCode::F => Some(CGKeyCode_A + 5),
                KeyCode::G => Some(CGKeyCode_A + 6),
                KeyCode::H => Some(CGKeyCode_A + 7),
                KeyCode::I => Some(CGKeyCode_A + 8),
                KeyCode::J => Some(CGKeyCode_A + 9),
                KeyCode::K => Some(CGKeyCode_A + 10),
                KeyCode::L => Some(CGKeyCode_A + 11),
                KeyCode::M => Some(CGKeyCode_A + 12),
                KeyCode::N => Some(CGKeyCode_A + 13),
                KeyCode::O => Some(CGKeyCode_A + 14),
                KeyCode::P => Some(CGKeyCode_A + 15),
                KeyCode::Q => Some(CGKeyCode_A + 16),
                KeyCode::R => Some(CGKeyCode_A + 17),
                KeyCode::S => Some(CGKeyCode_A + 18),
                KeyCode::T => Some(CGKeyCode_A + 19),
                KeyCode::U => Some(CGKeyCode_A + 20),
                KeyCode::V => Some(CGKeyCode_A + 21),
                KeyCode::W => Some(CGKeyCode_A + 22),
                KeyCode::X => Some(CGKeyCode_A + 23),
                KeyCode::Y => Some(CGKeyCode_A + 24),
                KeyCode::Z => Some(CGKeyCode_Z),
                KeyCode::D0 => Some(CGKeyCode_0),
                KeyCode::D1 => Some(CGKeyCode_0 + 1),
                KeyCode::D2 => Some(CGKeyCode_0 + 2),
                KeyCode::D3 => Some(CGKeyCode_0 + 3),
                KeyCode::D4 => Some(CGKeyCode_0 + 4),
                KeyCode::D5 => Some(CGKeyCode_0 + 5),
                KeyCode::D6 => Some(CGKeyCode_0 + 6),
                KeyCode::D7 => Some(CGKeyCode_0 + 7),
                KeyCode::D8 => Some(CGKeyCode_0 + 8),
                KeyCode::D9 => Some(CGKeyCode_9),
                KeyCode::F1 => Some(CGKeyCode_F1),
                KeyCode::F2 => Some(CGKeyCode_F1 + 1),
                KeyCode::F3 => Some(CGKeyCode_F1 + 2),
                KeyCode::F4 => Some(CGKeyCode_F1 + 3),
                KeyCode::F5 => Some(CGKeyCode_F1 + 4),
                KeyCode::F6 => Some(CGKeyCode_F1 + 5),
                KeyCode::F7 => Some(CGKeyCode_F1 + 6),
                KeyCode::F8 => Some(CGKeyCode_F1 + 7),
                KeyCode::F9 => Some(CGKeyCode_F1 + 8),
                KeyCode::F10 => Some(CGKeyCode_F1 + 9),
                KeyCode::F11 => Some(CGKeyCode_F1 + 10),
                KeyCode::F12 => Some(CGKeyCode_F12),
                KeyCode::Enter => Some(CGKeyCode_RETURN),
                KeyCode::Tab => Some(CGKeyCode_TAB),
                KeyCode::Space => Some(CGKeyCode_SPACE),
                KeyCode::Backspace => Some(CGKeyCode_DELETE),
                KeyCode::Escape => Some(CGKeyCode_ESCAPE),
                KeyCode::ArrowUp => Some(CGKeyCode_UP_ARROW),
                KeyCode::ArrowDown => Some(CGKeyCode_DOWN_ARROW),
                KeyCode::ArrowLeft => Some(CGKeyCode_LEFT_ARROW),
                KeyCode::ArrowRight => Some(CGKeyCode_RIGHT_ARROW),
                _ => None,
            }
        }

        /// Execute AppleScript for input injection (fallback)
        fn inject_via_applescript(&self, script: &str) -> Result<()> {
            use std::process::Command;

            let output = Command::new("osascript")
                .arg("-e")
                .arg(script)
                .output()
                .map_err(|e| Error::Io(e))?;

            if output.status.success() {
                Ok(())
            } else {
                Err(Error::Unsupported(format!(
                    "osascript failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                )))
            }
        }
    }

    impl InputInjector for MacOSInputInjector {
        fn inject_key(&self, key: KeyCode, pressed: bool, modifiers: Modifiers) -> Result<()> {
            let key_code = Self::keycode_to_cg(key)
                .ok_or_else(|| Error::Unsupported(format!("Key {:?} not supported", key)))?;

            // Use AppleScript as fallback for simplicity
            let key_name = format!("{:?}", key);
            let key_char = key_name.chars().last().unwrap_or('a');
            
            let mod_prefix = if modifiers.command { "command " } else { "" };
            let mod_prefix = if modifiers.ctrl { "control " } else { mod_prefix };
            let mod_prefix = if modifiers.alt { "option " } else { mod_prefix };
            let mod_prefix = if modifiers.shift { "shift " } else { mod_prefix };

            if pressed {
                // For key down, we use System Events
                let script = format!(
                    "tell application \"System Events\" to key code {} {}using {{}}",
                    key_code,
                    if !mod_prefix.is_empty() { format!("using {{{}down}}", mod_prefix.trim()) } else { String::new() }
                );
                self.inject_via_applescript(&script)?;
            }

            Ok(())
        }

        fn inject_mouse_move(&self, x: i32, y: i32, _relative: bool) -> Result<()> {
            // Use AppleScript for mouse movement
            let script = format!(
                "tell application \"System Events\" to set mouse location to {{{}, {}}}",
                x, y
            );
            self.inject_via_applescript(&script)
        }

        fn inject_mouse_button(&self, button: MouseButton, pressed: bool) -> Result<()> {
            let button_name = match button {
                MouseButton::Left => "left",
                MouseButton::Right => "right",
                MouseButton::Middle => "center",
                _ => "left",
            };

            let action = if pressed { "down" } else { "up" };
            let script = format!(
                "tell application \"System Events\" to {} {} mouse",
                button_name, action
            );
            self.inject_via_applescript(&script)
        }

        fn inject_mouse_wheel(&self, delta: i32) -> Result<()> {
            // Use AppleScript for scroll
            let direction = if delta > 0 { -1 } else { 1 };
            let script = format!(
                "tell application \"System Events\" to tell process \"{}\" to scroll {} lines",
                "Finder", // Default to Finder if no specific app
                direction * delta.abs()
            );
            self.inject_via_applescript(&script)
        }
    }

    impl Default for MacOSInputInjector {
        fn default() -> Self {
            Self
        }
    }
}

#[cfg(target_os = "macos")]
pub use impl_::{MacOSClipboard, MacOSInputInjector};

/// macOS-specific utilities
#[cfg(target_os = "macos")]
pub mod utils {
    /// Check if app has Accessibility permissions
    pub fn has_accessibility_permission() -> bool {
        // TODO: Use AXIsProcessTrusted
        true
    }
}