//! `moth-addon`: checks, signs and packs addons for their authors.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use semver::Version;
use serde_json::{Value, json};

use super::{
    directory, git,
    package::{self, Package},
    signing::{self, Secret},
};
use crate::updates;

const HELP: &str = "\
Checks, signs and packs MOTH addons. See docs/publishing.md.

  new-key <file>             Make a signing key. Do this once, and keep the file private.
  check <addon>              Check an addon: a folder, a .zip file or a git address.
  sign <folder> <key file>   Sign an addon. Do this again after every change.
  pack <folder> [to folder]  Make a .zip file to share.
  entry <address>            Check a published addon, and print its entry for a directory.
  check-directory <file>     Check a directory.json.
  prepare <folder> <name> <address> <key file>
                             For a repository with an addon in each folder: sign them all
                             and write its directory.json.
  release <folder> <version> <key file>
                             For MOTH's own installers: write their signed update.json.";

/// Returns what to print.
pub fn run(arguments: &[String]) -> Result<String, String> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["new-key", file] => new_key(Path::new(file)),
        ["check", addon] => check(addon),
        ["sign", folder, key] => sign(Path::new(folder), Path::new(key)),
        ["pack", folder] => pack(Path::new(folder), Path::new(".")),
        ["pack", folder, to] => pack(Path::new(folder), Path::new(to)),
        ["entry", address] => entry(address),
        ["check-directory", file] => check_directory(Path::new(file)),
        ["prepare", folder, name, address, key] => {
            prepare(Path::new(folder), name, address, Path::new(key))
        }
        ["release", folder, version, key] => {
            updates::sign(Path::new(folder), version, &read_key(Path::new(key))?)
        }
        [] | ["help" | "--help" | "-h"] => Ok(HELP.into()),
        _ => Err(format!("this is not a complete command.\n\n{HELP}")),
    }
}

fn moth() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| unreachable!("Cargo checks this"))
}

fn new_key(file: &Path) -> Result<String, String> {
    let secret = Secret::new()?;
    let mut options = OpenOptions::new();
    // Never over an older key: without it, its addons cannot be updated.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(file)
        .and_then(|mut file| file.write_all(secret.to_text().as_bytes()))
        .map_err(|e| format!("could not make {}: {e}", file.display()))?;
    Ok(format!(
        "Made {}. Keep it private, and keep a copy somewhere safe: without it you cannot\n\
         sign updates. It does not belong in the addon's folder or repository.\n\n\
         Your public key, which you can share:\n{}",
        file.display(),
        secret.key()
    ))
}

fn read_key(file: &Path) -> Result<Secret, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("could not read the key: {e}"))?;
    Secret::read(&text)
}

fn check(addon: &str) -> Result<String, String> {
    if git::is_address(addon) {
        let download = git::download(addon)?;
        return package::read(&download.files, &moth()).map(|package| describe(&package));
    }
    package::read(Path::new(addon), &moth()).map(|package| describe(&package))
}

fn describe(package: &Package) -> String {
    let manifest = &package.manifest;
    let permissions: Vec<String> = manifest
        .permissions
        .iter()
        .map(|permission| super::permission_name(*permission))
        .collect();
    let list = if permissions.is_empty() {
        "none".into()
    } else {
        permissions.join(", ")
    };
    let signature = match package.key {
        Some(key) => format!("signed with {key}"),
        None => "not signed".into(),
    };
    format!(
        "{} {} ({}) is a valid addon.\nPermissions: {list}\nSignature:   {signature}",
        manifest.name, manifest.version, manifest.id
    )
}

fn sign(folder: &Path, key: &Path) -> Result<String, String> {
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let secret = read_key(key)?;
    let package = package::open(folder, &moth())?;
    refuse_secrets(&package)?;
    if !folder.join(super::manifest::FILE).is_file() {
        return Err("give the folder that has addon.json in it".into());
    }
    let path = folder.join(signing::FILE);
    fs::write(&path, secret.sign(package.files())?)
        .map_err(|e| format!("could not write {}: {e}", path.display()))?;
    // Reads it all again, as MOTH will.
    let signed = package::read(folder, &moth())?;
    let warning = if keeps_line_endings(folder) {
        ""
    } else {
        "\n\nThis folder is in a git repository. Git can change line endings, and then the\n\
         signature no longer fits. Put a file called .gitattributes in the addon's folder\n\
         with this line, and commit it with the addon:\n\n* -text"
    };
    Ok(format!("{}{warning}", describe(&signed)))
}

/// Whether git, if it is used here, leaves the addon's files exactly as they are.
fn keeps_line_endings(folder: &Path) -> bool {
    let Ok(full) = fs::canonicalize(folder) else {
        return true;
    };
    let attributes = fs::read_to_string(folder.join(".gitattributes")).unwrap_or_default();
    attributes.lines().any(|line| line.trim() == "* -text")
        || !full.ancestors().any(|path| path.join(".git").exists())
}

fn refuse_secrets(package: &Package) -> Result<(), String> {
    let mut files = package.files().iter();
    match files.find(|(_, bytes)| signing::is_secret(bytes)) {
        Some((name, _)) => Err(format!(
            "{name} is a private signing key. Move it out of the addon's folder"
        )),
        None => Ok(()),
    }
}

fn pack(folder: &Path, to: &Path) -> Result<String, String> {
    let package = package::read(folder, &moth())?;
    refuse_secrets(&package)?;
    let manifest = &package.manifest;
    let path = to.join(format!("{}-{}.zip", manifest.id, manifest.version));
    write_zip(&path, package.files()).map_err(|e| match e.downcast_ref::<io::Error>() {
        Some(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            format!("{} already exists", path.display())
        }
        _ => format!("could not write {}: {e}", path.display()),
    })?;
    Ok(format!(
        "{}\nPackage:     {}",
        describe(&package),
        path.display()
    ))
}

fn write_zip(path: &PathBuf, files: &signing::Files) -> Result<(), Box<dyn std::error::Error>> {
    let mut zip = zip::ZipWriter::new(File::create_new(path)?);
    let mut files: Vec<_> = files.iter().collect();
    files.sort();
    for (name, bytes) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
    }
    zip.finish()?.sync_all()?;
    Ok(())
}

fn entry(address: &str) -> Result<String, String> {
    let download = git::download(address)?;
    let package = package::read(&download.files, &moth())?;
    let entry = listing(&package, address)?;
    serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())
}

fn listing(package: &Package, address: &str) -> Result<Value, String> {
    let key = package
        .key
        .ok_or("only signed addons can be in a directory. Sign it, commit that and try again")?;
    let manifest = &package.manifest;
    Ok(json!({
        "id": manifest.id,
        "name": manifest.name,
        "author": manifest.author,
        "description": manifest.description,
        "version": manifest.version,
        "permissions": manifest.permissions,
        "address": address,
        "key": key,
    }))
}

fn prepare(folder: &Path, name: &str, address: &str, key: &Path) -> Result<String, String> {
    let mut report = String::new();
    let mut addons = Vec::new();
    for path in package::installed(folder).map_err(|e| e.to_string())? {
        let id = path.file_name().unwrap_or_default().to_string_lossy();
        report += &sign(&path, key).map_err(|e| format!("{id}: {e}"))?;
        report += "\n\n";
        let package = package::read(&path, &moth())?;
        addons.push(listing(&package, &format!("{address}#{id}"))?);
    }
    let list = json!({"schema": directory::SCHEMA, "name": name, "addons": addons});
    let text = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())? + "\n";
    if let Some(problem) = directory::parse(&text)?.problems.first() {
        return Err(problem.clone());
    }
    let file = folder.join(directory::FILE);
    fs::write(&file, text).map_err(|e| format!("could not write {}: {e}", file.display()))?;
    Ok(format!("{report}Wrote {}.", file.display()))
}

fn check_directory(file: &Path) -> Result<String, String> {
    let directory = directory::parse(&directory::read(file)?)?;
    if directory.problems.is_empty() {
        Ok(format!("All {} addons are fine.", directory.addons.len()))
    } else {
        Err(directory.problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"id": "lamp", "name": "Lamp", "version": "1.2.0", "author": "A",
        "description": "D", "api_version": "1", "entry": "main.js", "permissions": ["notifications"]}"#;

    #[test]
    fn an_author_can_make_a_key_sign_and_pack() {
        let temp = tempfile::tempdir().unwrap();
        let path = |name: &str| temp.path().join(name).to_string_lossy().into_owned();
        let tool = |arguments: &[&str]| {
            let arguments: Vec<String> = arguments.iter().map(|a| (*a).into()).collect();
            run(&arguments)
        };
        let (addon, key) = (path("lamp"), path("my.key"));
        fs::create_dir(&addon).unwrap();
        fs::write(path("lamp/addon.json"), MANIFEST).unwrap();
        fs::write(path("lamp/main.js"), "1").unwrap();

        assert!(tool(&["check", &addon]).unwrap().contains("not signed"));
        let made = tool(&["new-key", &key]).unwrap();
        let public = made.lines().last().unwrap();
        assert!(tool(&["new-key", &key]).is_err());
        let signed = tool(&["sign", &addon, &key]).unwrap();
        assert!(signed.contains(&format!("signed with {public}")) && !signed.contains("-text"));
        tool(&["pack", &addon, &path("")]).unwrap();
        assert!(
            tool(&["check", &path("lamp-1.2.0.zip")])
                .unwrap()
                .contains(public)
        );
        assert!(
            tool(&["pack", &addon, &path("")])
                .unwrap_err()
                .contains("already exists")
        );

        // Changing anything needs a new signature.
        fs::write(path("lamp/main.js"), "2").unwrap();
        for command in ["check", "pack"] {
            let error = tool(&[command, &addon]).unwrap_err();
            assert!(error.contains("not the ones that were signed"), "{error}");
        }
        fs::create_dir(path(".git")).unwrap();
        assert!(tool(&["sign", &addon, &key]).unwrap().contains("* -text"));
        fs::write(path("lamp/.gitattributes"), "* -text\n").unwrap();
        assert!(!tool(&["sign", &addon, &key]).unwrap().contains("* -text"));

        // A private key must not get out.
        fs::copy(&key, path("lamp/notes.txt")).unwrap();
        assert!(
            tool(&["sign", &addon, &key])
                .unwrap_err()
                .contains("private signing key")
        );
        assert!(tool(&["what"]).is_err() && tool(&[]).unwrap().contains("new-key"));
    }
}
