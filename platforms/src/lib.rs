//! Platform abstraction layer for clipboard and input injection
//!
//! Provides implementations of `core::clipboard::ClipboardProvider` and
//! `core::input_injector::InputInjector` for various operating systems.

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

// Re-export platform-specific types for convenience
#[cfg(target_os = "windows")]
pub use windows::{WindowsClipboard, WindowsInputInjector};
#[cfg(target_os = "macos")]
pub use macos::{MacOSClipboard, MacOSInputInjector};
#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::{LinuxClipboard, LinuxInputInjector};

