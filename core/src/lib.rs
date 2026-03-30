//! Core business logic for lanclipboard
//!
//! Modules:
//! - `clipboard`: Cross-platform clipboard abstraction
//! - `sync`: Multi-device synchronization engine
//! - `input_control`: Master-slave input control (KVM)
//! - `input_injector`: Trait for platform input injection
//! - `history`: Local history storage and retrieval
//! - `prd`: PRD-specific tools (templates, tags)

pub mod clipboard;
pub mod sync;
pub mod input_control;
pub mod input_injector;
pub mod history;
pub mod prd;

pub use shared::{Error, Result};
