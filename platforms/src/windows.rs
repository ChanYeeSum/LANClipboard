//! Windows platform implementation
//! Uses Win32 API for clipboard and SendInput for input injection

use core::clipboard::ClipboardProvider;
use core::clipboard::ClipboardFormat;
use core::input_injector::InputInjector;
use shared::types::*;
use shared::Error;

#[cfg(target_os = "windows")]
mod impl_ {
    use super::*;
    use winapi::um::winuser::*;
    use winapi::um::winbase::*;
    use winapi::shared::minwindef::*;
    use std::ptr::null_mut;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    /// Windows Clipboard Provider
    pub struct WindowsClipboard;

    impl WindowsClipboard {
        fn wide_string(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(Some(0)).collect()
        }

        fn wide_to_string(wide: *const u16) -> String {
            if wide.is_null() {
                return String::new();
            }
            unsafe {
                let len = (0..).take_while(|&i| *wide.offset(i) != 0).count();
                let slice = std::slice::from_raw_parts(wide, len);
                OsString::from_wide(slice).to_string_lossy().into_owned()
            }
        }
    }

    impl ClipboardProvider for WindowsClipboard {
        fn get_text(&self) -> Result<String> {
            unsafe {
                if OpenClipboard(null_mut()) == FALSE {
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }
                let h = GetClipboardData(CF_UNICODETEXT);
                if h.is_null() {
                    CloseClipboard();
                    return Ok(String::new());
                }
                let ptr = GlobalLock(h);
                if ptr.is_null() {
                    CloseClipboard();
                    return Ok(String::new());
                }
                let text = Self::wide_to_string(ptr as *const u16);
                GlobalUnlock(h);
                CloseClipboard();
                Ok(text)
            }
        }

        fn set_text(&self, text: &str) -> Result<()> {
            unsafe {
                if OpenClipboard(null_mut()) == FALSE {
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }
                EmptyClipboard();

                let wide = Self::wide_string(text);
                let len = wide.len() * 2;

                let h = GlobalAlloc(GMEM_MOVEABLE, len);
                if h.is_null() {
                    CloseClipboard();
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }

                let ptr = GlobalLock(h) as *mut u16;
                if ptr.is_null() {
                    GlobalFree(h);
                    CloseClipboard();
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }

                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(h);

                if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                    GlobalFree(h);
                    CloseClipboard();
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }

                CloseClipboard();
                Ok(())
            }
        }

        fn clear(&self) -> Result<()> {
            unsafe {
                if OpenClipboard(null_mut()) == FALSE {
                    return Err(Error::Io(std::io::Error::last_os_error()));
                }
                EmptyClipboard();
                CloseClipboard();
                Ok(())
            }
        }

        fn get_image(&self) -> Result<Option<ImageData>> {
            // TODO: implement using CF_BITMAP/CF_DIB
            Ok(None)
        }

        fn set_image(&self, _image: &ImageData) -> Result<()> {
            Err(Error::Unsupported("Image clipboard not implemented".into()))
        }

        fn has_text(&self) -> Result<bool> {
            self.get_text().map(|s| !s.is_empty())
        }

        fn has_image(&self) -> Result<bool> {
            Ok(false)
        }

        fn supported_formats(&self) -> Result<Vec<ClipboardFormat>> {
            Ok(vec![ClipboardFormat::Text])
        }
    }

    /// Windows Input Injector using SendInput
    pub struct WindowsInputInjector;

    impl WindowsInputInjector {
        /// Convert platform-independent KeyCode to Windows virtual key code
        fn vk_from_keycode(key: KeyCode) -> u16 {
            match key {
                // A-Z: ASCII codes 0x41-0x5A
                KeyCode::A => 0x41,
                KeyCode::B => 0x42,
                KeyCode::C => 0x43,
                KeyCode::D => 0x44,
                KeyCode::E => 0x45,
                KeyCode::F => 0x46,
                KeyCode::G => 0x47,
                KeyCode::H => 0x48,
                KeyCode::I => 0x49,
                KeyCode::J => 0x4A,
                KeyCode::K => 0x4B,
                KeyCode::L => 0x4C,
                KeyCode::M => 0x4D,
                KeyCode::N => 0x4E,
                KeyCode::O => 0x4F,
                KeyCode::P => 0x50,
                KeyCode::Q => 0x51,
                KeyCode::R => 0x52,
                KeyCode::S => 0x53,
                KeyCode::T => 0x54,
                KeyCode::U => 0x55,
                KeyCode::V => 0x56,
                KeyCode::W => 0x57,
                KeyCode::X => 0x58,
                KeyCode::Y => 0x59,
                KeyCode::Z => 0x5A,
                // 0-9: ASCII codes 0x30-0x39
                KeyCode::D0 => 0x30,
                KeyCode::D1 => 0x31,
                KeyCode::D2 => 0x32,
                KeyCode::D3 => 0x33,
                KeyCode::D4 => 0x34,
                KeyCode::D5 => 0x35,
                KeyCode::D6 => 0x36,
                KeyCode::D7 => 0x37,
                KeyCode::D8 => 0x38,
                KeyCode::D9 => 0x39,
                // Function keys
                KeyCode::F1 => VK_F1 as u16,
                KeyCode::F2 => VK_F2 as u16,
                KeyCode::F3 => VK_F3 as u16,
                KeyCode::F4 => VK_F4 as u16,
                KeyCode::F5 => VK_F5 as u16,
                KeyCode::F6 => VK_F6 as u16,
                KeyCode::F7 => VK_F7 as u16,
                KeyCode::F8 => VK_F8 as u16,
                KeyCode::F9 => VK_F9 as u16,
                KeyCode::F10 => VK_F10 as u16,
                KeyCode::F11 => VK_F11 as u16,
                KeyCode::F12 => VK_F12 as u16,
                // Special keys
                KeyCode::Escape => VK_ESCAPE as u16,
                KeyCode::Enter => VK_RETURN as u16,
                KeyCode::Space => VK_SPACE as u16,
                KeyCode::Tab => VK_TAB as u16,
                KeyCode::Backspace => VK_BACK as u16,
                KeyCode::Delete => VK_DELETE as u16,
                // Arrow keys
                KeyCode::ArrowUp => VK_UP as u16,
                KeyCode::ArrowDown => VK_DOWN as u16,
                KeyCode::ArrowLeft => VK_LEFT as u16,
                KeyCode::ArrowRight => VK_RIGHT as u16,
                // Navigation keys
                KeyCode::Home => VK_HOME as u16,
                KeyCode::End => VK_END as u16,
                KeyCode::PageUp => VK_PRIOR as u16,
                KeyCode::PageDown => VK_NEXT as u16,
                KeyCode::Insert => VK_INSERT as u16,
                // Modifier keys
                KeyCode::Control => VK_CONTROL as u16,
                KeyCode::Shift => VK_SHIFT as u16,
                KeyCode::Alt => VK_MENU as u16,
                KeyCode::Meta => VK_LWIN as u16,
                _ => 0,
            }
        }

        /// Convert mouse button to Windows mouse event flag
        fn button_to_flag(button: MouseButton, pressed: bool) -> u32 {
            let flag = match button {
                MouseButton::Left => MOUSEEVENTF_LEFTDOWN,
                MouseButton::Right => MOUSEEVENTF_RIGHTDOWN,
                MouseButton::Middle => MOUSEEVENTF_MIDDLEDOWN,
                MouseButton::Backward => MOUSEEVENTF_XDOWN,
                MouseButton::Forward => MOUSEEVENTF_XDOWN,
            };
            if pressed { flag } else { flag << 1 } // UP flags are DOWN << 1
        }
    }

    impl InputInjector for WindowsInputInjector {
        fn inject_key(&self, key: KeyCode, pressed: bool, _modifiers: Modifiers) -> Result<()> {
            let vk = Self::vk_from_keycode(key);
            if vk == 0 {
                return Err(Error::Unsupported(format!("Key code {:?} not supported", key)));
            }

            unsafe {
                let mut input: INPUT = std::mem::zeroed();
                input.type_ = INPUT_KEYBOARD;
                (*input.u.ki_mut()).wVk = vk;
                (*input.u.ki_mut()).wScan = 0;
                (*input.u.ki_mut()).dwFlags = if pressed { 0 } else { KEYEVENTF_KEYUP };
                (*input.u.ki_mut()).time = 0;
                (*input.u.ki_mut()).dwExtraInfo = 0;

                let result = SendInput(
                    1,
                    &mut input,
                    std::mem::size_of::<INPUT>() as i32,
                );

                if result != 1 {
                    Err(Error::Io(std::io::Error::last_os_error()))
                } else {
                    Ok(())
                }
            }
        }

        fn inject_mouse_move(&self, x: i32, y: i32, relative: bool) -> Result<()> {
            let flags = if relative {
                MOUSEEVENTF_MOVE
            } else {
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE
            };

            let (abs_x, abs_y) = if !relative {
                let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) } as i32;
                let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) } as i32;
                let ax = (x.max(0).min(screen_w) as f64 / screen_w as f64 * 65535.0) as i32;
                let ay = (y.max(0).min(screen_h) as f64 / screen_h as f64 * 65535.0) as i32;
                (ax, ay)
            } else {
                (x, y)
            };

            unsafe {
                let mut input: INPUT = std::mem::zeroed();
                input.type_ = INPUT_MOUSE;
                (*input.u.mi_mut()).dx = abs_x;
                (*input.u.mi_mut()).dy = abs_y;
                (*input.u.mi_mut()).mouseData = 0;
                (*input.u.mi_mut()).dwFlags = flags;
                (*input.u.mi_mut()).time = 0;
                (*input.u.mi_mut()).dwExtraInfo = 0;

                let result = SendInput(
                    1,
                    &mut input,
                    std::mem::size_of::<INPUT>() as i32,
                );

                if result != 1 {
                    Err(Error::Io(std::io::Error::last_os_error()))
                } else {
                    Ok(())
                }
            }
        }

        fn inject_mouse_button(&self, button: MouseButton, pressed: bool) -> Result<()> {
            let flag = Self::button_to_flag(button, pressed);

            unsafe {
                let mut input: INPUT = std::mem::zeroed();
                input.type_ = INPUT_MOUSE;
                (*input.u.mi_mut()).dx = 0;
                (*input.u.mi_mut()).dy = 0;
                (*input.u.mi_mut()).mouseData = match button {
                    MouseButton::Backward => 1, // XBUTTON1
                    MouseButton::Forward => 2, // XBUTTON2
                    _ => 0,
                } as u32;
                (*input.u.mi_mut()).dwFlags = flag;
                (*input.u.mi_mut()).time = 0;
                (*input.u.mi_mut()).dwExtraInfo = 0;

                let result = SendInput(
                    1,
                    &mut input,
                    std::mem::size_of::<INPUT>() as i32,
                );

                if result != 1 {
                    Err(Error::Io(std::io::Error::last_os_error()))
                } else {
                    Ok(())
                }
            }
        }

        fn inject_mouse_wheel(&self, delta: i32) -> Result<()> {
            unsafe {
                let mut input: INPUT = std::mem::zeroed();
                input.type_ = INPUT_MOUSE;
                (*input.u.mi_mut()).dx = 0;
                (*input.u.mi_mut()).dy = 0;
                (*input.u.mi_mut()).mouseData = delta as u32;
                (*input.u.mi_mut()).dwFlags = MOUSEEVENTF_WHEEL;
                (*input.u.mi_mut()).time = 0;
                (*input.u.mi_mut()).dwExtraInfo = 0;

                let result = SendInput(
                    1,
                    &mut input,
                    std::mem::size_of::<INPUT>() as i32,
                );

                if result != 1 {
                    Err(Error::Io(std::io::Error::last_os_error()))
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use impl_::{WindowsClipboard, WindowsInputInjector};