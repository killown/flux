//! Core utility functions and cross-cutting concerns for Flux.
//!
//! This module provides shared logic for path resolution, filesystem
//! operations, and shell command execution.

pub mod config;
pub mod deps;
pub mod extension_template;
pub mod glob;
pub mod helpers;
pub mod hwga;
pub mod icon;
pub mod media;
pub mod path;
pub mod search;
pub(crate) mod text_encoding;
pub mod xattr;
pub mod xdg_user_dirs;
pub mod xml;

pub use config::*;
pub use path::{osstr_to_bytes, strip_current_dir};

/// System-level configuration constants for utilities.
pub mod constants {}
