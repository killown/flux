use crate::domain::model::AppMsg;
use std::sync::OnceLock;

pub mod ai;
pub mod archive;
pub mod bulk_rename;
pub mod db;
pub mod downloads;
pub mod excerpt;
pub mod fonts;
pub mod git;
pub mod inspector;
pub mod keyring;
pub mod loader;
pub mod luks;
pub mod mounts;
pub mod network;
pub mod search;
pub mod song;
pub mod tasks;
pub mod terminal;
pub mod thumbnails;
pub mod trash;
pub mod window_control;

/// Global communication channel for sending messages to the main application loop from background threads.
pub static SENDER: OnceLock<relm4::Sender<AppMsg>> = OnceLock::new();

pub mod constants {
    /// Recursive filename search flushes a batch to the UI at this many results.
    pub const SEARCH_BATCH_SIZE: usize = 500;
    /// Recursive filename search flushes a non-empty batch after this many milliseconds.
    pub const SEARCH_FLUSH_INTERVAL_MS: u64 = 16;
    /// Content search reads files in blocks of this many bytes.
    pub const CONTENT_SEARCH_CHUNK_BYTES: usize = 256 * 1024;
    /// Content search skips a file with a NUL byte in its first this-many bytes.
    pub const CONTENT_SEARCH_BINARY_SNIFF_BYTES: usize = 1024;
}
