//! macOS platform implementation
//! Uses pbcopy/pbpaste for clipboard and osascript for input injection

use core::clipboard::ClipboardProvider;
use core::clipboard::ClipboardFormat;
use core::input_injector::InputInjector;
use shared::types::*;
use shared::Error;

#[cfg(target_os = "macos")]
mod impl_ {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    /// macOS Clipboard Provider using pbcopy/pbpaste
    pub struct MacOSClipboard;

    impl MacOSClipboard {
        fn execute_cmd(cmd: &str, input: Option<&[u8]>) -> std::io::Result<Vec<u8>> {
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
                    format!("Command {} failed", cmd),
                ))
            }
        }
    }

    impl ClipboardProvider for MacOSClipboard {
        fn get_text(&self) -> Result<String> {
            let output = Self::execute_cmd("pbpaste", None).map_err(Error::Io)?;
            String::from_utf8(output)
                .map_err(|e| Error::InvalidData(format!("Invalid UTF-8: {}", e)))
        }

        fn set_text(&self, text: &str) -> Result<()> {
            Self::execute_cmd("pbcopy", Some(text.as_bytes())).map_err(Error::Io)?;
            Ok(())
        }

        fn clear(&self) -> Result<()> {
            self.set_text("")
        }

        fn get_image(&self) -> Result<Option<ImageData>> {
            Ok(None)
        }

        fn set_image(&self, _image: &ImageData) -> Result<()> {
            Err(Error::Unsupported(
                "Image clipboard not implemented for macOS".into(),
            ))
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

    /// macOS Input Injector using AppleScript
    pub struct MacOSInputInjector;

    impl MacOSInputInjector {
        fn inject_via_applescript(&self, script: &str) -> Result<()> {
            let output = Command::new("osascript")
                .arg("-e")
                .arg(script)
                .output()
                .map_err(Error::Io)?;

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
        fn inject_key(&self, key: KeyCode, pressed: bool, _modifiers: Modifiers) -> Result<()> {
            // Simplified: just use keystroke via AppleScript
            if pressed {
                let key_name = match key {
                    KeyCode::A => "a",
                    KeyCode::B => "b",
                    KeyCode::C => "c",
                    KeyCode::D => "d",
                    KeyCode::E => "e",
                    KeyCode::F => "f",
                    KeyCode::G => "g",
                    KeyCode::H => "h",
                    KeyCode::I => "i",
                    KeyCode::J => "j",
                    KeyCode::K => "k",
                    KeyCode::L => "l",
                    KeyCode::M => "m",
                    KeyCode::N => "n",
                    KeyCode::O => "o",
                    KeyCode::P => "p",
                    KeyCode::Q => "q",
                    KeyCode::R => "r",
                    KeyCode::S => "s",
                    KeyCode::T => "t",
                    KeyCode::U => "u",
                    KeyCode::V => "v",
                    KeyCode::W => "w",
                    KeyCode::X => "x",
                    KeyCode::Y => "y",
                    KeyCode::Z => "z",
                    KeyCode::Enter => "return",
                    KeyCode::Tab => "tab",
                    KeyCode::Space => "space",
                    KeyCode::Backspace => "delete",
                    KeyCode::Escape => "escape",
                    KeyCode::ArrowUp => "up arrow",
                    KeyCode::ArrowDown => "down arrow",
                    KeyCode::ArrowLeft => "left arrow",
                    KeyCode::ArrowRight => "right arrow",
                    _ => return Err(Error::Unsupported(format!("Key {:?} not supported", key))),
                };
                let script =
                    format!("tell application \"System Events\" to keystroke \"{}\"", key_name);
                self.inject_via_applescript(&script)?;
            }
            Ok(())
        }

        fn inject_mouse_move(&self, x: i32, y: i32, _relative: bool) -> Result<()> {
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
            let direction = if delta > 0 { -1 } else { 1 };
            let script = format!(
                "tell application \"System Events\" to tell process \"Finder\" to scroll {} lines",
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
