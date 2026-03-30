//! Clipboard trait definition (re-exported for convenience)
//!
//! Platform crates (platforms) implement this trait.
//! Core depends on this abstraction, not on platform specifics.

use shared::types::*;

/// Trait for injecting input events (keyboard, mouse)
pub trait InputInjector {
    fn inject_key(&self, key: KeyCode, pressed: bool, modifiers: Modifiers) -> Result<()>;
    fn inject_mouse_move(&self, x: i32, y: i32, relative: bool) -> Result<()>;
    fn inject_mouse_button(&self, button: MouseButton, pressed: bool) -> Result<()>;
    fn inject_mouse_wheel(&self, delta: i32) -> Result<()>;
}
