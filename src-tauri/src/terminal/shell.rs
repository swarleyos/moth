//! Which shell to run, and where.

use std::path::{Path, PathBuf};

use super::TerminalError;

/// Finds the shell the user chose, or a sensible one if they have not.
pub fn program(chosen: &str) -> Result<PathBuf, TerminalError> {
    let chosen = chosen.trim();
    if chosen.is_empty() {
        return default_program().ok_or_else(|| TerminalError::ShellNotFound("default".into()));
    }
    let path = expand_home(chosen);
    let found = if path.components().count() > 1 {
        (path.is_absolute() && exists(&path)).then_some(path)
    } else {
        on_path(chosen)
    };
    found.ok_or_else(|| TerminalError::ShellNotFound(chosen.into()))
}

#[cfg(windows)]
fn default_program() -> Option<PathBuf> {
    ["pwsh.exe", "powershell.exe", "cmd.exe"]
        .into_iter()
        .find_map(on_path)
}

#[cfg(not(windows))]
fn default_program() -> Option<PathBuf> {
    std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute() && exists(shell))
        .or_else(|| ["bash", "sh"].into_iter().find_map(on_path))
}

pub fn start_directory(chosen: &str) -> Result<PathBuf, TerminalError> {
    let folder = match chosen.trim() {
        "" => expand_home("~"),
        chosen => expand_home(chosen),
    };
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(TerminalError::NoStartDirectory(folder))
    }
}

pub fn display_name(program: &Path) -> String {
    program
        .file_stem()
        .unwrap_or(program.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn expand_home(text: &str) -> PathBuf {
    let home = || std::env::home_dir().unwrap_or_default();
    match text.strip_prefix('~') {
        Some("") => home(),
        Some(rest) if rest.starts_with(['/', '\\']) => home().join(&rest[1..]),
        _ => PathBuf::from(text),
    }
}

/// Searches PATH. Relative entries are skipped: what they contain depends on
/// the current folder.
fn on_path(name: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if cfg!(windows) && Path::new(name).extension().is_none() {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            extensions
                .iter()
                .map(move |extension| folder.join(format!("{name}{extension}")))
        })
        .find(|path| exists(path))
}

/// Programs from the Microsoft Store are links that cannot be followed, so a
/// link counts as existing.
fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|data| !data.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_shells_by_name_path_and_default() {
        let name = if cfg!(windows) { "cmd" } else { "sh" };
        let found = program(name).unwrap();
        assert!(found.is_absolute());
        assert_eq!(program(&found.to_string_lossy()).unwrap(), found);
        assert_eq!(display_name(&found), name);
        assert!(program("").unwrap().is_absolute());
    }

    #[test]
    fn refuses_folders_and_relative_paths() {
        for shell in ["./sh", "bin/sh", "no-such-shell", "/"] {
            assert!(program(shell).is_err(), "{shell}");
        }
    }

    #[test]
    fn start_directory_defaults_to_home() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(start_directory("").unwrap(), home);
        assert_eq!(start_directory(" ~ ").unwrap(), home);
        assert!(start_directory("~/no-such-folder").is_err());
    }
}
