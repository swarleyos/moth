//! Files in folders that the user chose for an addon.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

const MAX_FILES: usize = 20_000;
/// Files and folders looked at, in case someone chooses a whole disk.
const MAX_VISITED: usize = 200_000;
/// Keeps the answer well within the size of one message.
const MAX_NAME_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 16;

#[derive(Debug, Serialize)]
pub struct Listing {
    /// Inside the folder, with `/` between the parts.
    pub files: Vec<String>,
    /// False if there was too much to list.
    pub complete: bool,
}

/// Finds files with one of these endings, in the folder and those inside it.
pub fn list(folder: &Path, endings: &[String]) -> Result<Listing, String> {
    let mut search = Search {
        endings: endings.iter().map(|ending| ending.to_lowercase()).collect(),
        listing: Listing {
            files: Vec::new(),
            complete: true,
        },
        visited: 0,
        bytes: 0,
    };
    search
        .enter(folder, "", 0)
        .map_err(|e| format!("could not read the folder: {e}"))?;
    let mut listing = search.listing;
    listing.files.sort_by_cached_key(|name| name.to_lowercase());
    Ok(listing)
}

struct Search {
    endings: Vec<String>,
    listing: Listing,
    visited: usize,
    bytes: usize,
}

impl Search {
    fn enter(&mut self, folder: &Path, prefix: &str, depth: usize) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            self.visited += 1;
            if self.visited > MAX_VISITED
                || self.listing.files.len() == MAX_FILES
                || self.bytes > MAX_NAME_BYTES
            {
                self.listing.complete = false;
                return Ok(());
            }
            // A name that is not Unicode could not be asked for later.
            let Ok(entry) = entry else { continue };
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // Does not follow links, which could lead out of the folder or in circles.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{prefix}{name}");
            if kind.is_dir() {
                if depth == MAX_DEPTH {
                    self.listing.complete = false;
                } else {
                    // One folder that cannot be read should not hide the others.
                    let _ = self.enter(&entry.path(), &format!("{path}/"), depth + 1);
                }
            } else if kind.is_file() && self.wants(&name) {
                self.bytes += path.len();
                self.listing.files.push(path);
            }
        }
        Ok(())
    }

    fn wants(&self, name: &str) -> bool {
        name.rsplit_once('.')
            .is_some_and(|(_, ending)| self.endings.contains(&ending.to_lowercase()))
    }
}

/// The real path of a file, if it really is inside the folder.
pub fn find(folder: &Path, name: &str) -> Result<PathBuf, String> {
    // The same answer for everything, so it does not tell what exists elsewhere.
    let missing = || format!("{name:?} is not in the folder");
    let root = folder.canonicalize().map_err(|_| missing())?;
    let file = root.join(name).canonicalize().map_err(|_| missing())?;
    if file.starts_with(&root) && file.is_file() {
        Ok(file)
    } else {
        Err(missing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_finds_what_is_in_the_folder() {
        let temp = tempfile::tempdir().unwrap();
        let music = temp.path().join("music");
        fs::create_dir_all(music.join("B/deep")).unwrap();
        for name in [
            "music/b.MP3",
            "music/B/deep/a.flac",
            "music/note.txt",
            "music/.hidden.mp3",
            "secret.mp3",
        ] {
            fs::write(temp.path().join(name), "").unwrap();
        }
        let listing = list(&music, &["mp3".into(), "flac".into()]).unwrap();
        assert_eq!(listing.files, ["b.MP3", "B/deep/a.flac"]);
        assert!(listing.complete);

        assert!(find(&music, "B/deep/a.flac").is_ok());
        let outside = temp.path().join("secret.mp3");
        for bad in [
            "../secret.mp3",
            "B/../../secret.mp3",
            "missing.mp3",
            "B",
            "",
            &outside.to_string_lossy(),
        ] {
            assert!(find(&music, bad).is_err(), "{bad}");
        }
    }
}
