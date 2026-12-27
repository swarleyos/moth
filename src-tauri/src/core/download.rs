//! Downloads one file with the system's own `curl`, which Windows and nearly every
//! Linux come with. MOTH has no network code itself, and only gets here when the
//! user presses a button.

use std::{
    fs, io,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use super::paths;

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// This system has no curl.
    NoCurl,
    /// The server says that there is no such file.
    NotFound,
    Other(String),
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NoCurl => "curl is not installed".into(),
            Failure::NotFound => "the server does not have it".into(),
            Failure::Other(reason) => reason,
        }
    }
}

/// Saves what is at an `https://` address, if it is at most `max_bytes`.
pub fn fetch(address: &str, to: &Path, max_bytes: u64, timeout: Duration) -> Result<(), Failure> {
    if !address.starts_with("https://") {
        return Err(Failure::Other(
            "the address must start with https://".into(),
        ));
    }
    let output = curl(address, to, max_bytes, timeout)
        .output()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Failure::NoCurl,
            _ => Failure::Other(format!("could not start curl: {e}")),
        })?;
    if !output.status.success() {
        if output.stdout.ends_with(b"404") {
            return Err(Failure::NotFound);
        }
        let text = String::from_utf8_lossy(&output.stderr);
        let line = text.lines().rfind(|line| !line.trim().is_empty());
        let reason = line.unwrap_or("it failed").trim();
        return Err(Failure::Other(format!("could not download it: {reason}")));
    }
    // Older versions of curl only know the limit if the server says the size.
    let size = fs::metadata(to).map_err(|e| Failure::Other(e.to_string()))?;
    if size.len() > max_bytes {
        return Err(Failure::Other("the download is too large".into()));
    }
    Ok(())
}

fn curl(address: &str, to: &Path, max_bytes: u64, timeout: Duration) -> Command {
    // Its full path, so that no other program of that name runs instead.
    #[cfg(windows)]
    let program = {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Path::new(&system).join("System32").join("curl.exe")
    };
    #[cfg(not(windows))]
    let program = "curl";
    let mut command = Command::new(program);
    command
        // Ignores the user's curl settings. This must come first.
        .arg("--disable")
        .args(["--fail", "--silent", "--show-error", "--location"])
        // Also when the server sends it somewhere else.
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--max-redirs", "5", "--globoff"])
        .args(["--connect-timeout", "20"])
        .args(["--max-time", &timeout.as_secs().to_string()])
        .args(["--max-filesize", &max_bytes.to_string()])
        .args(["--write-out", "%{http_code}"])
        .arg("--output")
        .arg(to)
        .args(["--url", address])
        .stdin(Stdio::null());
    // Tests have a server of their own, with a certificate of its own.
    if let Some(certificate) = paths::home().map(|home| home.join("test-ca.pem"))
        && certificate.is_file()
    {
        command.arg("--cacert").arg(certificate);
        #[cfg(windows)]
        command.arg("--ssl-no-revoke");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_is_ever_asked() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("x");
        for address in ["http://127.0.0.1:9/", "file:///C:/x", "-o/x", ""] {
            let failure = fetch(address, &file, 10, Duration::from_secs(1)).unwrap_err();
            assert!(String::from(failure).contains("https://"), "{address}");
        }
        // Nothing listens there.
        let failure = fetch("https://127.0.0.1:9/", &file, 10, Duration::from_secs(5));
        assert!(matches!(failure, Err(Failure::Other(_))), "{failure:?}");
        assert!(!file.exists());
    }
}
