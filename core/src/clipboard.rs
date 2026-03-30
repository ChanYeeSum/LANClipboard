//! Clipboard abstraction
//!
//! Defines `ClipboardProvider` trait that all platform implementations must satisfy.
//! Core uses this trait to read/write clipboard without knowing the platform.

use shared::types::*;

/// Trait for reading and writing system clipboard
pub trait ClipboardProvider: Send + Sync {
    /// Get plain text from clipboard
    fn get_text(&self) -> Result<String>;

    /// Set clipboard text (replaces existing content)
    fn set_text(&self, text: &str) -> Result<()>;

    /// Get image from clipboard
    fn get_image(&self) -> Result<Option<ImageData>>;

    /// Set clipboard image
    fn set_image(&self, image: &ImageData) -> Result<()>;

    /// Clear clipboard contents
    fn clear(&self) -> Result<()>;

    /// Check if clipboard contains text
    fn has_text(&self) -> Result<bool>;

    /// Check if clipboard contains image
    fn has_image(&self) -> Result<bool>;

    /// List supported formats
    fn supported_formats(&self) -> Result<Vec<ClipboardFormat>>;
}

/// Supported clipboard formats (extensible)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardFormat {
    Text,
    Image,
    Html,
    // TODO: Files, custom types
}

pub struct ClipboardManager {
    provider: Box<dyn ClipboardProvider>,
}

impl ClipboardManager {
    pub fn new(provider: Box<dyn ClipboardProvider>) -> Self {
        Self { provider }
    }

    pub fn get_text(&self) -> Result<String> {
        self.provider.get_text()
    }

    pub fn set_text(&self, text: &str) -> Result<()> {
        self.provider.set_text(text)
    }

    pub fn get_image(&self) -> Result<Option<ImageData>> {
        self.provider.get_image()
    }

    pub fn set_image(&self, image: &ImageData) -> Result<()> {
        self.provider.set_image(image)
    }

    pub fn clear(&self) -> Result<()> {
        self.provider.clear()
    }

    pub fn has_text(&self) -> Result<bool> {
        self.provider.has_text()
    }

    pub fn has_image(&self) -> Result<bool> {
        self.provider.has_image()
    }

    pub fn supported_formats(&self) -> Result<Vec<ClipboardFormat>> {
        self.provider.supported_formats()
    }
}
