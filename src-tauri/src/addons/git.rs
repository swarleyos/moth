//! Downloads repositories, only when the user presses a button. GitHub offers them as
//! zip files. For other servers it takes the user's own `git`.

use std::{
    ffi::OsStr,
    fs::File,
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

use super::package;
use crate::core::{
    download::{Failure, fetch},
    names::is_safe_path,
};

const TIMEOUT: Duration = Duration::from_secs(120);
const MAX_ZIP_BYTES: u64 = 50 * 1024 * 1024;
const NO_GIT: &str = "git is not installed. Get it from git-scm.com";

/// Whether what the user typed is meant as an address rather than a path.
pub fn is_address(text: &str) -> bool {
    text.contains("://") || text.starts_with("git@")
}

/// Files from a repository, which are deleted when this is dropped.
pub struct Download {
    _temporary: TempDir,
    pub files: PathBuf,
}

/// The newest files of a repository's main branch. `#folder` at the end of the
/// address means only that folder.
pub fn download(address: &str) -> Result<Download, String> {
    let (repository, folder) = check(address)?;
    let (temporary, files) = match github_zip(repository).map(|zip| unzip(&zip, folder)) {
        Some(Ok(done)) => done,
        Some(Err(Failure::Other(reason))) => return Err(reason),
        // Git may have a sign-in for a private one, or be there when curl is not.
        Some(Err(Failure::NotFound)) => cloned(repository, folder).map_err(|e| {
            if e == NO_GIT {
                "GitHub has no public repository at this address".into()
            } else {
                e
            }
        })?,
        Some(Err(Failure::NoCurl)) | None => cloned(repository, folder)?,
    };
    if !files.is_dir() {
        return Err(format!("the repository has no folder {folder:?}"));
    }
    Ok(Download {
        _temporary: temporary,
        files,
    })
}

fn cloned(repository: &str, folder: &str) -> Result<(TempDir, PathBuf), String> {
    let temporary = clone(repository, "https", TIMEOUT)?;
    let files = files(&temporary).join(folder);
    Ok((temporary, files))
}

/// The zip file that GitHub makes of a repository's main branch.
fn github_zip(repository: &str) -> Option<String> {
    let path = repository.strip_prefix("https://github.com/")?;
    let path = path.trim_end_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    let plain = |text: &str| {
        !text.is_empty()
            && text != "."
            && text != ".."
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    (plain(owner) && plain(name))
        .then(|| format!("https://github.com/{owner}/{name}/archive/HEAD.zip"))
}

fn unzip(address: &str, folder: &str) -> Result<(TempDir, PathBuf), Failure> {
    let temporary = temporary().map_err(Failure::Other)?;
    let zip = temporary.path().join("repository.zip");
    fetch(address, &zip, MAX_ZIP_BYTES, TIMEOUT)?;
    let files = files(&temporary);
    package::unpack(&zip, folder, &files).map_err(Failure::Other)?;
    Ok((temporary, files))
}

fn temporary() -> Result<TempDir, String> {
    tempfile::Builder::new()
        .prefix("moth-addon-")
        .tempdir()
        .map_err(|e| format!("could not download it: {e}"))
}

/// Only HTTPS: it proves which server answers, and git's other kinds of address
/// can read local files or run programs. Returns the repository and the folder.
pub fn check(address: &str) -> Result<(&str, &str), String> {
    let (address, folder) = address.split_once('#').unwrap_or((address, ""));
    let rest = address
        .strip_prefix("https://")
        .ok_or("the address of a repository must start with https://")?;
    if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("the address contains a space".into());
    }
    let server = rest.split('/').next().unwrap_or_default();
    if server.is_empty() || server.len() == rest.len() {
        return Err("the address must name a server and a repository".into());
    }
    // It is saved and shown, so it must not hold a secret.
    if server.contains('@') {
        return Err("leave the name and password out of the address".into());
    }
    if !folder.is_empty() && !is_safe_path(folder) {
        return Err(format!("{folder:?} is not a folder in a repository"));
    }
    Ok((address, folder))
}

fn clone(address: &str, protocol: &str, timeout: Duration) -> Result<TempDir, String> {
    let fail = |e: io::Error| format!("could not download it: {e}");
    let folder = temporary()?;
    let messages = folder.path().join("messages");
    let mut command = git(folder.path().join("files").as_os_str(), address, protocol);
    command.stderr(File::create(&messages).map_err(fail)?);
    let mut child = command.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => NO_GIT.into(),
        _ => format!("could not start git: {e}"),
    })?;

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(fail)? {
            break status;
        }
        if started.elapsed() > timeout {
            // Both fail only if it has already ended.
            let _ = child.kill();
            let _ = child.wait();
            return Err("the download took too long".into());
        }
        thread::sleep(Duration::from_millis(50));
    };
    if status.success() {
        return Ok(folder);
    }
    let messages = std::fs::read(&messages).unwrap_or_default();
    Err(format!(
        "git: {}",
        reason(&String::from_utf8_lossy(&messages))
    ))
}

fn git(target: &OsStr, address: &str, protocol: &str) -> Command {
    let mut command = Command::new("git");
    command
        // Exactly the files in the repository, without running anything on them.
        .args(["-c", "core.autocrlf=false", "-c", "core.symlinks=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(["clone", "--quiet", "--depth=1", "--single-branch"])
        .args(["--no-tags", "--no-recurse-submodules", "--template=", "--"])
        .arg(address)
        .arg(target)
        .env("GIT_ALLOW_PROTOCOL", protocol)
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        // Fail instead of asking for a password where nobody can see it.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The line of git's output that says what went wrong.
fn reason(messages: &str) -> &str {
    // Servers such as GitHub also answer like this when there is no such repository.
    let sign_in = [
        "could not read Username",
        "interactivity",
        "Authentication failed",
    ];
    if sign_in.iter().any(|words| messages.contains(words)) {
        return "the server asks for a sign-in. Check the address, or the repository is private";
    }
    let mut lines = messages.lines().map(str::trim).filter(|l| !l.is_empty());
    let fatal = lines.clone().find_map(|line| line.strip_prefix("fatal: "));
    fatal.or_else(|| lines.next_back()).unwrap_or("it failed")
}

/// Where the repository's files are inside a download.
fn files(download: &TempDir) -> PathBuf {
    Path::join(download.path(), "files")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn run(folder: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.test"])
            .args(args)
            .current_dir(folder)
            .status();
        assert!(status.unwrap().success());
    }

    #[test]
    fn accepts_only_plain_https_addresses() {
        let plain = "https://example.test/someone/addon.git";
        assert_eq!(check(plain), Ok((plain, "")));
        let folder = format!("{plain}#addons/music");
        assert_eq!(check(&folder), Ok((plain, "addons/music")));
        for (address, reason) in [
            ("http://example.test/a", "https://"),
            ("file:///C:/a", "https://"),
            ("ext::sh -c evil", "https://"),
            ("git@example.test:a/b", "https://"),
            ("https://name:secret@example.test/a", "password"),
            ("https://example.test", "a repository"),
            ("https:///a", "a server"),
            ("https://example.test/a b", "space"),
            ("https://example.test/a#../../up", "not a folder"),
            ("https://example.test/a#C:/up", "not a folder"),
        ] {
            let error = check(address).unwrap_err();
            assert!(error.contains(reason), "{address}: {error}");
        }
        assert!(!is_address("C:\\addons\\music") && !is_address("/home/me/addon"));
        assert!(is_address("https://example.test/a") && is_address("git@example.test:a/b"));
    }

    #[test]
    fn knows_where_github_has_zip_files() {
        let zip = Some("https://github.com/a/b.c/archive/HEAD.zip".to_owned());
        for address in ["a/b.c", "a/b.c.git", "a/b.c/"] {
            assert_eq!(github_zip(&format!("https://github.com/{address}")), zip);
        }
        for address in [
            "https://github.com/a",
            "https://github.com/a/b/tree/main",
            "https://github.com/a/..",
            "https://github.com/a/b?x=1",
            "https://github.com.example.test/a/b",
            "https://example.test/a/b",
        ] {
            assert_eq!(github_zip(address), None, "{address}");
        }
    }

    #[test]
    fn downloads_the_newest_files_and_cleans_up() {
        let source = tempfile::tempdir().unwrap();
        run(source.path(), &["init", "--quiet"]);
        for text in ["old\n", "new\n"] {
            fs::write(source.path().join("main.js"), text).unwrap();
            run(source.path(), &["add", "."]);
            run(source.path(), &["commit", "--quiet", "-m", "x"]);
        }
        let address = format!(
            "file:///{}",
            source
                .path()
                .display()
                .to_string()
                .replace('\\', "/")
                .trim_start_matches('/')
        );
        let download = clone(&address, "file", TIMEOUT).unwrap();
        assert_eq!(
            fs::read(files(&download).join("main.js")).unwrap(),
            b"new\n"
        );
        let folder = download.path().to_path_buf();
        // Git marks some of its files as read-only.
        download.close().unwrap();
        assert!(!folder.exists());

        // The same repository, with only HTTPS allowed as in real use.
        let error = clone(&address, "https", TIMEOUT).unwrap_err();
        assert!(error.contains("not allowed"), "{error}");
        let error = clone(&address, "file", Duration::ZERO).map(|_| ());
        assert_eq!(error.unwrap_err(), "the download took too long");
    }
}
