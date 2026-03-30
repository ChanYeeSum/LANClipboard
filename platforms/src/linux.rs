//! Linux platform implementation
//! Supports both X11 (with XTest) and Wayland (via external tools)

use core::clipboard::ClipboardProvider;
use core::clipboard::ClipboardFormat;
use core::input_injector::InputInjector;
use shared::types::*;
use shared::Error;

#[cfg(all(unix, not(target_os = "macos")))]
mod impl_ {
    use super::*;
    use std::process::Command;
    use std::env;

    /// Auto-detect: Wayland if $WAYLAND_DISPLAY is set, else X11
    fn is_wayland() -> bool {
        env::var("WAYLAND_DISPLAY").is_ok()
    }

    /// Linux Clipboard Provider
    /// Uses xclip/xsel for X11, wl-copy/wl-paste for Wayland
    pub struct LinuxClipboard;

    impl LinuxClipboard {
        /// Execute external clipboard command
        fn execute_cmd(cmd: &str, args: &[&str], input: Option<&[u8]>) -> std::io::Result<Vec<u8>> {
            let mut child = Command::new(cmd)
                .args(args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;

            if let Some(data) = input {
                use std::io::Write;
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

        /// Check if a command exists
        fn command_exists(cmd: &str) -> bool {
            Command::new("which")
                .arg(cmd)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }

        /// Get available clipboard tool
        fn get_clipboard_tool() -> Option<(&'static str, &'static str)> {
            if is_wayland() {
                if Self::command_exists("wl-copy") && Self::command_exists("wl-paste") {
                    Some(("wl-copy", "wl-paste"))
                } else {
                    None
                }
            } else {
                if Self::command_exists("xclip") {
                    Some(("xclip", "xclip"))
                } else if Self::command_exists("xsel") {
                    Some(("xsel", "xsel"))
                } else {
                    None
                }
            }
        }
    }

    impl ClipboardProvider for LinuxClipboard {
        fn get_text(&self) -> Result<String> {
            let (_, paste_cmd) = Self::get_clipboard_tool()
                .ok_or_else(|| Error::Unsupported(
                    "No clipboard tool found. Install xclip, xsel, or wl-clipboard".into()
                ))?;

            let output = if is_wayland() {
                Self::execute_cmd(paste_cmd, &["--no-newline"], None)
                    .map_err(|e| Error::Io(e))?
            } else {
                if paste_cmd == "xclip" {
                    Self::execute_cmd(paste_cmd, &["-selection", "clipboard", "-o"], None)
                        .map_err(|e| Error::Io(e))?
                } else {
                    Self::execute_cmd(paste_cmd, &["--clipboard", "--output"], None)
                        .map_err(|e| Error::Io(e))?
                }
            };

            String::from_utf8(output)
                .map_err(|e| Error::InvalidData(format!("Invalid UTF-8: {}", e)))
        }

        fn set_text(&self, text: &str) -> Result<()> {
            let (copy_cmd, _) = Self::get_clipboard_tool()
                .ok_or_else(|| Error::Unsupported(
                    "No clipboard tool found. Install xclip, xsel, or wl-clipboard".into()
                ))?;

            if is_wayland() {
                Self::execute_cmd(copy_cmd, &[], Some(text.as_bytes()))
                    .map_err(|e| Error::Io(e))?;
            } else {
                if copy_cmd == "xclip" {
                    Self::execute_cmd(copy_cmd, &["-selection", "clipboard", "-i"], Some(text.as_bytes()))
                        .map_err(|e| Error::Io(e))?;
                } else {
                    Self::execute_cmd(copy_cmd, &["--clipboard", "--input"], Some(text.as_bytes()))
                        .map_err(|e| Error::Io(e))?;
                }
            }

            Ok(())
        }

        fn clear(&self) -> Result<()> {
            self.set_text("")
        }

        fn get_image(&self) -> Result<Option<ImageData>> {
            // TODO: Implement image clipboard for Linux
            Ok(None)
        }

        fn set_image(&self, _image: &ImageData) -> Result<()> {
            Err(Error::Unsupported("Image clipboard not implemented for Linux".into()))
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

    /// Linux Input Injector using XTest extension (X11 only)
    pub struct LinuxInputInjector {
        display: Option<*mut std::ffi::c_void>,
    }

    // X11 key code mappings
    const X_KEYCODE_SHIFT: u8 = 50;
    const X_KEYCODE_CONTROL: u8 = 37;
    const X_KEYCODE_ALT: u8 = 64;
    const X_KEYCODE_SUPER: u8 = 133; // Windows/Super key

    impl LinuxInputInjector {
        pub fn new() -> Self {
            Self { display: None }
        }

        /// Convert KeyCode to X11 keycode
        fn keycode_to_x11(key: KeyCode) -> Option<u8> {
            // X11 keycodes are offset by 8 from the X protocol
            // These are typical Linux keycodes
            match key {
                KeyCode::A => Some(38),
                KeyCode::B => Some(56),
                KeyCode::C => Some(54),
                KeyCode::D => Some(40),
                KeyCode::E => Some(26),
                KeyCode::F => Some(41),
                KeyCode::G => Some(42),
                KeyCode::H => Some(43),
                KeyCode::I => Some(31),
                KeyCode::J => Some(44),
                KeyCode::K => Some(45),
                KeyCode::L => Some(46),
                KeyCode::M => Some(58),
                KeyCode::N => Some(57),
                KeyCode::O => Some(32),
                KeyCode::P => Some(33),
                KeyCode::Q => Some(24),
                KeyCode::R => Some(27),
                KeyCode::S => Some(39),
                KeyCode::T => Some(28),
                KeyCode::U => Some(30),
                KeyCode::V => Some(55),
                KeyCode::W => Some(25),
                KeyCode::X => Some(53),
                KeyCode::Y => Some(29),
                KeyCode::Z => Some(52),
                KeyCode::D0 => Some(19),
                KeyCode::D1 => Some(10),
                KeyCode::D2 => Some(11),
                KeyCode::D3 => Some(12),
                KeyCode::D4 => Some(13),
                KeyCode::D5 => Some(14),
                KeyCode::D6 => Some(15),
                KeyCode::D7 => Some(16),
                KeyCode::D8 => Some(17),
                KeyCode::D9 => Some(18),
                KeyCode::F1 => Some(67),
                KeyCode::F2 => Some(68),
                KeyCode::F3 => Some(69),
                KeyCode::F4 => Some(70),
                KeyCode::F5 => Some(71),
                KeyCode::F6 => Some(72),
                KeyCode::F7 => Some(73),
                KeyCode::F8 => Some(74),
                KeyCode::F9 => Some(75),
                KeyCode::F10 => Some(76),
                KeyCode::F11 => Some(95),
                KeyCode::F12 => Some(96),
                KeyCode::Escape => Some(9),
                KeyCode::Enter => Some(36),
                KeyCode::Space => Some(65),
                KeyCode::Tab => Some(23),
                KeyCode::Backspace => Some(22),
                KeyCode::Delete => Some(119),
                KeyCode::ArrowUp => Some(111),
                KeyCode::ArrowDown => Some(116),
                KeyCode::ArrowLeft => Some(113),
                KeyCode::ArrowRight => Some(114),
                KeyCode::Home => Some(110),
                KeyCode::End => Some(115),
                KeyCode::PageUp => Some(112),
                KeyCode::PageDown => Some(117),
                KeyCode::Insert => Some(118),
                KeyCode::Control => Some(X_KEYCODE_CONTROL),
                KeyCode::Shift => Some(X_KEYCODE_SHIFT),
                KeyCode::Alt => Some(X_KEYCODE_ALT),
                KeyCode::Meta => Some(X_KEYCODE_SUPER),
                _ => None,
            }
        }

        /// Convert MouseButton to X11 button number
        fn button_to_x11(button: MouseButton) -> u8 {
            match button {
                MouseButton::Left => 1,
                MouseButton::Middle => 2,
                MouseButton::Right => 3,
                MouseButton::Backward => 8,
                MouseButton::Forward => 9,
            }
        }

        /// Inject input using xdotool (fallback)
        fn inject_via_xdotool(&self, args: &[&str]) -> Result<()> {
            let output = Command::new("xdotool")
                .args(args)
                .output()
                .map_err(|e| Error::Io(e))?;

            if output.status.success() {
                Ok(())
            } else {
                Err(Error::Unsupported(format!(
                    "xdotool failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                )))
            }
        }
    }

    impl InputInjector for LinuxInputInjector {
        fn inject_key(&self, key: KeyCode, pressed: bool, modifiers: Modifiers) -> Result<()> {
            if is_wayland() {
                return Err(Error::Unsupported(
                    "Wayland does not support input injection (security restriction)".into()
                ));
            }

            // Use xdotool as it's the most reliable cross-distro solution
            let key_name = format!("{:?}", key).to_lowercase();
            let cmd = if pressed { "keydown" } else { "keyup" };

            // Build modifier string
            let mut mod_str = String::new();
            if modifiers.ctrl { mod_str.push_str("ctrl+"); }
            if modifiers.shift { mod_str.push_str("shift+"); }
            if modifiers.alt { mod_str.push_str("alt+"); }
            if modifiers.meta { mod_str.push_str("super+"); }

            let key_combo = format!("{}{}", mod_str, key_name);

            self.inject_via_xdotool(&[cmd, &key_combo])
        }

        fn inject_mouse_move(&self, x: i32, y: i32, relative: bool) -> Result<()> {
            if is_wayland() {
                return Err(Error::Unsupported(
                    "Wayland does not support input injection".into()
                ));
            }

            if relative {
                self.inject_via_xdotool(&["mousemove_relative", "--", &x.to_string(), &y.to_string()])
            } else {
                self.inject_via_xdotool(&["mousemove", &x.to_string(), &y.to_string()])
            }
        }

        fn inject_mouse_button(&self, button: MouseButton, pressed: bool) -> Result<()> {
            if is_wayland() {
                return Err(Error::Unsupported(
                    "Wayland does not support input injection".into()
                ));
            }

            let btn = Self::button_to_x11(button);
            let cmd = if pressed { "mousedown" } else { "mouseup" };

            self.inject_via_xdotool(&[cmd, &btn.to_string()])
        }

        fn inject_mouse_wheel(&self, delta: i32) -> Result<()> {
            if is_wayland() {
                return Err(Error::Unsupported(
                    "Wayland does not support input injection".into()
                ));
            }

            // X11 mouse wheel: button 4 = scroll up, button 5 = scroll down
            let button = if delta > 0 { 4 } else { 5 };
            let clicks = delta.abs() / 120; // Standard wheel click

            for _ in 0..clicks.max(1) {
                self.inject_via_xdotool(&["click", &button.to_string()])?;
            }

            Ok(())
        }
    }

    impl Default for LinuxInputInjector {
        fn default() -> Self {
            Self::new()
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub use impl_::{LinuxClipboard, LinuxInputInjector};

/// Linux-specific utilities
#[cfg(all(unix, not(target_os = "macos")))]
pub mod utils {
    use std::env;

    /// Check if running under Wayland
    pub fn is_wayland() -> bool {
        env::var("WAYLAND_DISPLAY").is_ok()
    }

    /// Check if running under X11
    pub fn is_x11() -> bool {
        env::var("DISPLAY").is_ok() && !is_wayland()
    }

    /// Get current session type
    pub fn session_type() -> &'static str {
        if is_wayland() { "wayland" } else { "x11" }
    }
}