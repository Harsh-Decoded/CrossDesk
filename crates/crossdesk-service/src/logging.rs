//! The service has no window and no console, so it writes what happens to a file.

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::Mutex;

const LOG_FILE: &str = "service.log";
const MAX_LOG_BYTES: u64 = 1024 * 1024;

fn open(folder: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(LOG_FILE);
    // Start again when the file got big; the newest lines are the useful ones.
    let too_big = std::fs::metadata(&path).is_ok_and(|file| file.len() > MAX_LOG_BYTES);
    OpenOptions::new()
        .create(true)
        .append(!too_big)
        .write(true)
        .truncate(too_big)
        .open(path)
}

/// Sends log lines to `service.log` in `folder`. Without the file there are no logs.
pub fn start(folder: &Path) {
    if let Ok(file) = open(folder) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .try_init();
    }
}
