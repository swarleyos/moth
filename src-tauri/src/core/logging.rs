//! Local log files. Nothing here sends data anywhere.

use std::{error::Error, path::Path};

use tracing_appender::rolling::{RollingFileAppender, Rotation};

const DAYS_KEPT: usize = 7;

pub fn init(folder: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    std::fs::create_dir_all(folder)?;
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("moth")
        .filename_suffix("log")
        .max_log_files(DAYS_KEPT)
        .build(folder)?;
    tracing_subscriber::fmt()
        .with_writer(file)
        .with_ansi(false)
        .try_init()?;

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        default_hook(info);
    }));
    Ok(())
}
