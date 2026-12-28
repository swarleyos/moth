pub mod audio;
pub mod clipboard;
pub mod config;
pub mod download;
pub mod images;
pub mod logging;
pub mod mouse;
pub mod names;
pub mod paths;
pub mod programs;
pub mod shortcuts;
pub mod themes;

use serde::Serialize;

/// Something wrong with a file the user can edit.
#[derive(Debug, Serialize)]
pub struct Problem {
    pub file: String,
    pub message: String,
}
