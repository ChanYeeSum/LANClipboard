//! Shared types and constants for lanclipboard
//!
//! This crate defines all cross-crate types that need to be serialized
//! across the network or persisted to storage.

pub mod types;
pub mod constants;

// Re-export all types for convenience
pub use types::*;
