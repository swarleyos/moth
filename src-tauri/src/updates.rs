//! New versions of MOTH. It looks for one only when the user presses a button, and
//! only installs what is signed with the project's key. `docs/releasing.md` says
//! how a release is made.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::Duration,
};

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    addons::signing::{Key, Secret, is_signed_update, to_hex},
    core::{
        download::{Failure, fetch},
        names::is_safe_path,
    },
};

/// Beside the files of a release.
pub const FILE: &str = "update.json";
const SCHEMA: u32 = 1;
const MAX_LIST_BYTES: u64 = 64 * 1024;
const MAX_BYTES: u64 = 300 * 1024 * 1024;

/// `update.json`. The release is text, so that exactly what was signed is checked.
#[derive(Deserialize, Serialize)]
struct Signed {
    release: String,
    key: Key,
    signature: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Release {
    schema: u32,
    version: Version,
    files: Vec<Installer>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Installer {
    name: String,
    kind: Kind,
    /// Such as `x86_64`.
    arch: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    /// The Windows installer.
    Windows,
    /// A Linux program in one file, which can replace itself.
    AppImage,
    /// A Debian or Ubuntu package, which only an administrator can install.
    Deb,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        let ends = |end| name.ends_with(end);
        match () {
            () if ends("-setup.exe") => Some(Self::Windows),
            () if ends(".AppImage") => Some(Self::AppImage),
            () if ends(".deb") => Some(Self::Deb),
            () => None,
        }
    }

    /// What this copy of MOTH was installed from.
    fn installed() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if app_image().is_some() {
            Self::AppImage
        } else {
            Self::Deb
        }
    }
}

/// The file that MOTH runs from, if it is an AppImage.
fn app_image() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from)
}

/// What happened, and what is left to do.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Installed {
    /// The installer has started, and MOTH must close.
    Closing,
    /// The new version is there from the next start.
    Restart,
    /// The user has to install this file.
    Saved { path: PathBuf },
}

pub struct Updates {
    /// Where the files of the newest release are. Empty for nowhere yet.
    address: String,
    keys: Vec<Key>,
    current: Version,
    /// Only for downloaded installers, and emptied when MOTH starts.
    folder: PathBuf,
    /// Where files go that the user has to install.
    exports: PathBuf,
    /// What the last check found.
    found: Mutex<Option<(String, Installer)>>,
}

impl Updates {
    pub fn new(
        address: String,
        keys: Vec<Key>,
        current: Version,
        folder: PathBuf,
        exports: PathBuf,
    ) -> Self {
        if folder.exists()
            && let Err(error) = fs::remove_dir_all(&folder)
        {
            tracing::warn!(%error, "could not delete an old installer");
        }
        Self {
            address,
            keys,
            current,
            folder,
            exports,
            found: Mutex::default(),
        }
    }

    pub fn available(&self) -> bool {
        !self.address.is_empty()
    }

    /// The newer version, if there is one.
    pub fn check(&self) -> Result<Option<Version>, String> {
        if !self.available() {
            return Err("there is nowhere to look for updates yet".into());
        }
        let temporary = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
        let address = format!("{}/{FILE}", self.address);
        fetch(
            &address,
            temporary.path(),
            MAX_LIST_BYTES,
            Duration::from_secs(30),
        )
        .map_err(|failure| match failure {
            Failure::NotFound => "no version has been published there yet".into(),
            other => String::from(other),
        })?;
        let text = fs::read_to_string(temporary.path()).map_err(|e| e.to_string())?;
        let release = read(&text, &self.keys)?;
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        *found = None;
        if release.version <= self.current {
            return Ok(None);
        }
        let kind = Kind::installed();
        let file = release
            .files
            .into_iter()
            .find(|file| file.kind == kind && file.arch == std::env::consts::ARCH)
            .ok_or("the new version has no installer for this system")?;
        *found = Some((address_of(&self.address, &file.name)?, file));
        Ok(Some(release.version))
    }

    /// Downloads what the last check found, checks it and installs it.
    pub fn install(&self) -> Result<Installed, String> {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let (address, file) = found.clone().ok_or("check for updates first")?;
        drop(found);
        let folder = if file.kind == Kind::Deb {
            &self.exports
        } else {
            &self.folder
        };
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let path = folder.join(&file.name);
        fetch(
            &address,
            &path,
            MAX_BYTES.min(file.size),
            Duration::from_secs(1800),
        )?;
        if let Err(error) = verify(&path, &file) {
            // It must not be left where somebody could run it.
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        tracing::info!(file = %file.name, "update downloaded");
        match file.kind {
            Kind::Windows => {
                // Shows its progress, then starts MOTH again.
                std::process::Command::new(&path)
                    .args(["/P", "/R", "/UPDATE"])
                    .spawn()
                    .map_err(|e| format!("could not start the installer: {e}"))?;
                Ok(Installed::Closing)
            }
            Kind::AppImage => {
                let target = app_image().ok_or("MOTH does not run from an AppImage")?;
                replace(&path, &target).map_err(|e| format!("could not replace MOTH: {e}"))?;
                Ok(Installed::Restart)
            }
            Kind::Deb => Ok(Installed::Saved { path }),
        }
    }
}

fn address_of(base: &str, name: &str) -> Result<String, String> {
    if name.contains(['/', ' ']) || !is_safe_path(name) {
        return Err(format!("{name:?} is not a safe file name"));
    }
    Ok(format!("{base}/{name}"))
}

fn read(text: &str, keys: &[Key]) -> Result<Release, String> {
    let broken = |e: serde_json::Error| format!("{FILE} is not usable: {e}");
    let signed: Signed = serde_json::from_str(text).map_err(broken)?;
    if !keys.contains(&signed.key)
        || !is_signed_update(&signed.key, &signed.release, &signed.signature)
    {
        return Err("it is not signed by the MOTH project".into());
    }
    let release: Release = serde_json::from_str(&signed.release).map_err(broken)?;
    if release.schema != SCHEMA {
        return Err("this version of MOTH is too old to update itself".into());
    }
    Ok(release)
}

fn verify(path: &Path, file: &Installer) -> Result<(), String> {
    let (size, sha256) = measure(path).map_err(|e| e.to_string())?;
    if size == file.size && sha256 == file.sha256 {
        Ok(())
    } else {
        Err("the download is not the file that was signed".into())
    }
}

fn measure(path: &Path) -> io::Result<(u64, String)> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok((size, to_hex(&hash.finalize())));
        }
        hash.update(&buffer[..read]);
        size += read as u64;
    }
}

/// Puts a new program in the place of an old one, which may be running.
fn replace(new: &Path, old: &Path) -> io::Result<()> {
    let folder = old.parent().unwrap_or(Path::new("."));
    // First onto the same disk, so that the last step either happens or does not.
    let mut beside = tempfile::NamedTempFile::new_in(folder)?;
    io::copy(&mut fs::File::open(new)?, &mut beside)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        beside
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    beside.as_file().sync_all()?;
    beside.persist(old)?;
    fs::remove_file(new)
}

/// Writes `update.json` for the installers of `version` in a folder.
pub fn sign(folder: &Path, version: &str, secret: &Secret) -> Result<String, String> {
    let version = Version::parse(version).map_err(|e| format!("{version}: {e}"))?;
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let Some(kind) = Kind::of(&name) else {
            continue;
        };
        if !name.contains(&format!("_{version}_")) {
            return Err(format!("{name} is not from version {version}"));
        }
        address_of("", &name)?;
        let (size, sha256) = measure(&path).map_err(|e| format!("{name}: {e}"))?;
        files.push(Installer {
            name: name.into_owned(),
            kind,
            arch: "x86_64".into(),
            size,
            sha256,
        });
    }
    if files.is_empty() {
        return Err("there are no installers in this folder".into());
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let report: Vec<String> = files.iter().map(|f| format!("  {}", f.name)).collect();
    let release = serde_json::to_string(&Release {
        schema: SCHEMA,
        version,
        files,
    })
    .map_err(|e| e.to_string())?;
    let signed = Signed {
        key: secret.key(),
        signature: secret.sign_update(&release),
        release,
    };
    let text = serde_json::to_string_pretty(&signed).map_err(|e| e.to_string())? + "\n";
    read(&text, &[secret.key()])?;
    let path = folder.join(FILE);
    fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(format!(
        "Signed with {}:\n{}\nWrote {}.",
        secret.key(),
        report.join("\n"),
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_project_signed_is_accepted() {
        let temp = tempfile::tempdir().unwrap();
        let secret = Secret::new().unwrap();
        let name = "MOTH_2.0.0_x64-setup.exe";
        let path = temp.path().join(name);
        fs::write(&path, "installer").unwrap();
        fs::write(temp.path().join("notes.txt"), "x").unwrap();
        assert!(sign(temp.path(), "2.0.1", &secret).is_err());
        sign(temp.path(), "2.0.0", &secret).unwrap();
        let text = fs::read_to_string(temp.path().join(FILE)).unwrap();

        let release = read(&text, &[secret.key()]).unwrap();
        assert_eq!(release.files.len(), 1);
        assert_eq!(release.files[0].kind, Kind::Windows);
        verify(&path, &release.files[0]).unwrap();
        fs::write(&path, "INSTALLER").unwrap();
        assert!(verify(&path, &release.files[0]).is_err());

        let other = Secret::new().unwrap();
        assert!(read(&text, &[other.key()]).is_err());
        assert!(read(&text, &[]).is_err());
        assert!(read(&text.replace("2.0.0", "3.0.0"), &[secret.key()]).is_err());
        // Somebody else's signature under the project's name.
        let mut forged: Signed = serde_json::from_str(&text).unwrap();
        forged.signature = other.sign_update(&forged.release);
        let forged = serde_json::to_string(&forged).unwrap();
        assert!(read(&forged, &[secret.key()]).is_err());
    }

    #[test]
    fn names_cannot_lead_elsewhere() {
        assert_eq!(
            address_of("https://a.test/x", "a.exe").unwrap(),
            "https://a.test/x/a.exe"
        );
        for name in ["../a.exe", "a/b.exe", "C:\\a.exe", "a b.exe", "", "a?b"] {
            assert!(address_of("https://a.test", name).is_err(), "{name}");
        }
    }

    #[test]
    fn a_program_is_replaced_whole() {
        let temp = tempfile::tempdir().unwrap();
        let (new, old) = (temp.path().join("new"), temp.path().join("MOTH.AppImage"));
        fs::write(&new, "new").unwrap();
        fs::write(&old, "old").unwrap();
        replace(&new, &old).unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "new");
        assert!(!new.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&old).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
    }
}
