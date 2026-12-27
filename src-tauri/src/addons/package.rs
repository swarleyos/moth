//! Addon packages: a zip file, or a folder, with `addon.json` at the top.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use semver::Version;

use super::{
    manifest::{self, Manifest},
    signing::{self, Files, Key},
};
use crate::core::names::is_safe_path;

const MAX_FILES: usize = 500;
const MAX_BYTES: u64 = 20 * 1024 * 1024;

pub struct Package {
    pub manifest: Manifest,
    /// Who signed it, once that has been checked.
    pub key: Option<Key>,
    /// Paths use `/` and stay inside the package.
    files: Vec<(String, Vec<u8>)>,
}

/// Reads a whole package into memory and checks it. Nothing is written yet.
pub fn read(path: &Path, moth: &Version) -> Result<Package, String> {
    let mut package = open(path, moth)?;
    package.key = signing::check(&package.files)?;
    Ok(package)
}

/// Who signed an installed addon. An error means that its files have changed since.
pub fn signer(folder: &Path) -> Result<Option<Key>, String> {
    if !folder.join(signing::FILE).exists() {
        return Ok(None);
    }
    let mut contents = Contents::default();
    contents.add_folder(folder, "")?;
    signing::check(&contents.files)
}

/// Like `read`, without looking at the signature.
pub fn open(path: &Path, moth: &Version) -> Result<Package, String> {
    let mut contents = Contents::default();
    let kind = fs::metadata(path).map_err(|e| format!("could not open {}: {e}", path.display()))?;
    if kind.is_dir() {
        contents.add_folder(path, "")?;
    } else {
        contents.add_zip(path)?;
    }
    let mut files = contents.files;
    strip_top_folder(&mut files);

    let find = |name: &str| files.iter().find(|(file, _)| file == name);
    let (_, text) = find(manifest::FILE).ok_or("this is not an addon: it has no addon.json")?;
    let text = std::str::from_utf8(text).map_err(|_| "addon.json is not UTF-8 text")?;
    let manifest = Manifest::parse(text, moth).map_err(|e| format!("addon.json: {e}"))?;
    if find(&manifest.entry).is_none() {
        return Err(format!("{} is missing", manifest.entry));
    }
    Ok(Package {
        manifest,
        key: None,
        files,
    })
}

impl Package {
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// Puts the addon in `folder`, replacing an older copy. A failure leaves the
    /// older copy in place.
    pub fn install(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        // The leading dot keeps half-finished work out of the list of addons.
        let work = tempfile::Builder::new()
            .prefix(".installing-")
            .tempdir_in(folder)?;
        let new = work.path().join("new");
        for (name, bytes) in &self.files {
            let path = new.join(name);
            fs::create_dir_all(path.parent().unwrap_or(&new))?;
            fs::write(path, bytes)?;
        }
        let target = folder.join(&self.manifest.id);
        let old = work.path().join("old");
        let replacing = target.exists();
        if replacing {
            fs::rename(&target, &old)?;
        }
        fs::rename(&new, &target).inspect_err(|_| {
            if replacing && let Err(error) = fs::rename(&old, &target) {
                tracing::error!(%error, "could not put the old addon back");
            }
        })
    }
}

#[derive(Default)]
struct Contents {
    files: Vec<(String, Vec<u8>)>,
    bytes: u64,
}

impl Contents {
    fn add_folder(&mut self, folder: &Path, prefix: &str) -> Result<(), String> {
        let fail = |e: io::Error| format!("could not read {}: {e}", folder.display());
        for entry in fs::read_dir(folder).map_err(fail)? {
            let entry = entry.map_err(fail)?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if is_clutter(&name) {
                continue;
            }
            // Does not follow links, so a package cannot pull in files from elsewhere.
            let kind = entry.file_type().map_err(fail)?;
            if kind.is_dir() {
                self.add_folder(&entry.path(), &format!("{name}/"))?;
            } else if kind.is_file() {
                self.add(name, File::open(entry.path()).map_err(fail)?)?;
            } else {
                return Err(format!("{name} is a link, which packages cannot contain"));
            }
        }
        Ok(())
    }

    fn add_zip(&mut self, path: &Path) -> Result<(), String> {
        let fail = |e: zip::result::ZipError| format!("this is not a usable zip file: {e}");
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(fail)?;
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(fail)?;
            // Some Windows tools write backslashes.
            let name = entry.name().map_err(fail)?.replace('\\', "/");
            if entry.is_dir() || name.ends_with('/') || is_clutter(&name) {
                continue;
            }
            if entry.is_symlink() {
                return Err(format!("{name} is a link, which packages cannot contain"));
            }
            self.add(name, entry)?;
        }
        Ok(())
    }

    fn add(&mut self, name: String, file: impl Read) -> Result<(), String> {
        if !is_safe_path(&name) {
            return Err(format!("{name:?} is not a safe file name"));
        }
        // Names that differ only by case are the same file on Windows.
        let same = |(other, _): &(String, _)| other.to_lowercase() == name.to_lowercase();
        if self.files.iter().any(same) {
            return Err(format!("{name} is in the package twice"));
        }
        let mut bytes = Vec::new();
        // Counts what really comes out, because a zip file can claim any size.
        file.take(MAX_BYTES - self.bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("could not read {name}: {e}"))?;
        self.bytes += bytes.len() as u64;
        if self.bytes > MAX_BYTES || self.files.len() == MAX_FILES {
            return Err(format!(
                "the package is too large: the limit is {MAX_FILES} files and 20 MB"
            ));
        }
        self.files.push((name, bytes));
        Ok(())
    }
}

/// Unpacks part of a repository that a server has put in a zip file, inside one
/// folder. Nothing is written outside `to`.
pub fn unpack(zip: &Path, folder: &str, to: &Path) -> Result<(), String> {
    const MAX_BYTES: u64 = 200 * 1024 * 1024;
    let fail = |e: zip::result::ZipError| format!("the download is not usable: {e}");
    let file = File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(fail)?;
    let mut left = MAX_BYTES;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(fail)?;
        let name = entry.name().map_err(fail)?.into_owned();
        let inside = name.split_once('/').map_or("", |(_, rest)| rest);
        let wanted = match folder {
            "" => Some(inside),
            _ => inside
                .strip_prefix(folder)
                .and_then(|rest| rest.strip_prefix('/')),
        };
        let Some(path) = wanted.filter(|path| !path.is_empty()) else {
            continue;
        };
        if entry.is_dir() || is_clutter(path) {
            continue;
        }
        if !is_safe_path(path) {
            return Err(format!("{path:?} is not a safe file name"));
        }
        let target = to.join(path);
        let mut write = || {
            fs::create_dir_all(target.parent().unwrap_or(to))?;
            // Links become plain files, as with git.
            io::copy(
                &mut entry.by_ref().take(left + 1),
                &mut File::create(&target)?,
            )
        };
        let size = write().map_err(|e| format!("could not unpack {path}: {e}"))?;
        left = left
            .checked_sub(size)
            .ok_or("the repository is too large")?;
    }
    Ok(())
}

/// Files that systems and version control leave behind.
fn is_clutter(path: &str) -> bool {
    path.split('/').any(|part| {
        part == "__MACOSX" || (part.starts_with('.') && !part.trim_matches('.').is_empty())
    })
}

/// Zipping a folder often puts everything inside that folder.
fn strip_top_folder(files: &mut [(String, Vec<u8>)]) {
    let Some(top) = files
        .first()
        .and_then(|(name, _)| name.split_once('/'))
        .map(|(top, _)| format!("{top}/"))
    else {
        return;
    };
    if files.iter().all(|(name, _)| name.starts_with(&top)) {
        for (name, _) in files {
            name.drain(..top.len());
        }
    }
}

/// Folders that may hold an addon, in name order. Creates `folder` so it is easy to find.
pub fn installed(folder: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(folder)?;
    let mut found: Vec<PathBuf> = fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            let hidden = path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'));
            !hidden && path.join(manifest::FILE).is_file()
        })
        .collect();
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// Files in a zip, and part of the error they should cause.
    type Case<'a> = (&'a [(&'a str, &'a [u8])], &'a str);
    const MANIFEST: &str = r#"{"id": "test", "name": "T", "version": "1.0.0", "author": "A",
        "description": "D", "api_version": "1", "entry": "main.js"}"#;
    const MOTH: Version = Version::new(0, 1, 0);

    fn zip(folder: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let path = folder.join("package.zip");
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, bytes) in files {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    #[test]
    fn installs_from_a_zip_and_replaces_everything() {
        let temp = tempfile::tempdir().unwrap();
        let addons = temp.path().join("addons");
        let json = MANIFEST.as_bytes();
        let first = [("addon.json", json), ("main.js", b"1"), ("old.txt", b"x")];
        read(&zip(temp.path(), &first), &MOTH)
            .unwrap()
            .install(&addons)
            .unwrap();
        // In a folder, with Windows separators.
        let second = [("t\\addon.json", json), ("t\\main.js", b"2")];
        read(&zip(temp.path(), &second), &MOTH)
            .unwrap()
            .install(&addons)
            .unwrap();

        assert_eq!(fs::read(addons.join("test/main.js")).unwrap(), b"2");
        assert!(!addons.join("test/old.txt").exists());
        assert_eq!(installed(&addons).unwrap(), [addons.join("test")]);
        assert_eq!(fs::read_dir(&addons).unwrap().count(), 1);
    }

    #[test]
    fn unpacks_one_folder_of_a_repository() {
        let temp = tempfile::tempdir().unwrap();
        let files: [(&str, &[u8]); 5] = [
            ("repo-abc/directory.json", b"list"),
            ("repo-abc/lamp/main.js", b"1"),
            ("repo-abc/lamp/a/b.txt", b"2"),
            ("repo-abc/lamp/.gitattributes", b"3"),
            ("repo-abc/lamp2/main.js", b"4"),
        ];
        let path = zip(temp.path(), &files);
        let (one, all) = (temp.path().join("one"), temp.path().join("all"));
        unpack(&path, "lamp", &one).unwrap();
        assert_eq!(fs::read(one.join("a/b.txt")).unwrap(), b"2");
        assert_eq!(fs::read_dir(&one).unwrap().count(), 2);
        unpack(&path, "", &all).unwrap();
        assert!(all.join("directory.json").is_file() && all.join("lamp2/main.js").is_file());
        for name in ["repo/../../evil", "repo/C:/evil", "repo/a\\..\\..\\evil"] {
            let path = zip(temp.path(), &[(name, b"")]);
            assert!(unpack(&path, "", &all).is_err(), "{name}");
        }
    }

    #[test]
    fn installs_from_a_folder() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir_all(source.join(".git")).unwrap();
        fs::create_dir_all(source.join("assets")).unwrap();
        for (name, text) in [
            ("addon.json", MANIFEST),
            ("main.js", ""),
            ("assets/a.txt", "a"),
            (".git/config", "secret"),
        ] {
            fs::write(source.join(name), text).unwrap();
        }
        let addons = temp.path().join("addons");
        read(&source, &MOTH).unwrap().install(&addons).unwrap();
        assert!(addons.join("test/assets/a.txt").is_file());
        assert!(!addons.join("test/.git").exists());
    }

    #[test]
    fn unsafe_packages_are_refused() {
        let temp = tempfile::tempdir().unwrap();
        let json = MANIFEST.as_bytes();
        let huge = vec![0; MAX_BYTES as usize + 1];
        let cases: [Case; 7] = [
            (&[("../evil.js", b"")], "not a safe"),
            (&[("/evil.js", b"")], "not a safe"),
            (&[("C:/evil.js", b"")], "not a safe"),
            (&[("a.txt:stream", b"")], "not a safe"),
            (&[("addon.json", json), ("big", &huge)], "too large"),
            (&[("addon.json", json)], "main.js is missing"),
            (&[("readme.md", b"")], "not an addon"),
        ];
        for (files, expected) in cases {
            let error = read(&zip(temp.path(), files), &MOTH).err().unwrap();
            assert!(error.contains(expected), "{expected}: {error}");
        }
        let text = temp.path().join("text.zip");
        fs::write(&text, "not a zip").unwrap();
        assert!(read(&text, &MOTH).err().unwrap().contains("not a usable"));
    }
}
