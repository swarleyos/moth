//! Where MOTH keeps its files on each platform.

use std::{ffi::OsString, path::PathBuf};

use serde::Serialize;
use tauri::{Runtime, path::PathResolver};

const FOLDER: &str = if cfg!(windows) { "MOTH" } else { "moth" };

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Paths {
    pub config: PathBuf,
    pub themes: PathBuf,
    pub addons: PathBuf,
    pub addon_data: PathBuf,
    /// The list from the addon directory, as it was last downloaded.
    pub directory: PathBuf,
    /// The same for the official addons.
    pub official_directory: PathBuf,
    pub logs: PathBuf,
    /// Downloaded installers, until the next start.
    pub updates: PathBuf,
    /// Where exported themes go.
    pub exports: PathBuf,
}

impl Paths {
    /// `MOTH_HOME` puts everything under one folder, which keeps tests away from
    /// the user's real configuration.
    pub fn resolve<R: Runtime>(resolver: &PathResolver<R>) -> tauri::Result<Self> {
        if let Some(home) = home() {
            return Ok(Self::under(std::path::absolute(home)?));
        }
        let config = resolver.config_dir()?.join(FOLDER);
        let data = resolver.data_dir()?.join(FOLDER);
        Ok(Self {
            // %APPDATA% is shared by all kinds of data; XDG already separates config.
            config: if cfg!(windows) {
                config.join("config")
            } else {
                config
            },
            // Roaming on Windows, so these travel with the configuration.
            themes: data.join("themes"),
            addons: data.join("addons"),
            addon_data: data.join("addon-data"),
            directory: data.join("addon-directory.json"),
            official_directory: data.join("official-addons.json"),
            logs: resolver.local_data_dir()?.join(FOLDER).join("logs"),
            updates: resolver.local_data_dir()?.join(FOLDER).join("updates"),
            exports: resolver.download_dir().or_else(|_| resolver.home_dir())?,
        })
    }

    fn under(home: PathBuf) -> Self {
        Self {
            config: home.join("config"),
            themes: home.join("themes"),
            addons: home.join("addons"),
            addon_data: home.join("addon-data"),
            directory: home.join("addon-directory.json"),
            official_directory: home.join("official-addons.json"),
            logs: home.join("logs"),
            updates: home.join("updates"),
            exports: home.join("exports"),
        }
    }
}

/// The folder that `MOTH_HOME` puts everything in, if it is set.
pub fn home() -> Option<PathBuf> {
    home_override(std::env::var_os("MOTH_HOME"))
}

fn home_override(value: Option<OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_override_is_ignored() {
        assert_eq!(home_override(None), None);
        assert_eq!(home_override(Some("".into())), None);
        assert_eq!(home_override(Some("x".into())), Some("x".into()));
    }
}
