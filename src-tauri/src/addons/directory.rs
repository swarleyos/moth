//! An optional list of addons to choose from. It is one JSON file in a git
//! repository, which MOTH downloads only when the user presses a button. The format
//! is documented in `docs/publishing.md`.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    git,
    manifest::{Label, Permission, is_addon_id},
    signing::Key,
};
use crate::core::config::write_atomic;

pub const FILE: &str = "directory.json";
pub const SCHEMA: u32 = 1;
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ADDONS: usize = 5000;

/// Which list of addons.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The MOTH project's own addons.
    Official,
    /// The one that the user chose in Settings.
    Community,
}

/// Where the project's addons are, and the keys they are signed with. This is all
/// that MOTH knows about them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Official {
    /// Empty while there is no such place.
    pub address: String,
    pub keys: Vec<Key>,
    /// Where the files of MOTH's newest release are. Empty for nowhere yet.
    #[serde(default)]
    pub updates: String,
}

impl Official {
    /// `home` is the folder that tests use for everything. They can have their own
    /// `official.json` in it, which is never read in normal use.
    pub fn load(home: Option<&Path>) -> Self {
        let own = home.and_then(|home| fs::read_to_string(home.join("official.json")).ok());
        let text = own
            .as_deref()
            .unwrap_or(include_str!("../../official.json"));
        serde_json::from_str(text).unwrap_or_else(|error| {
            tracing::error!(%error, "official.json is not usable");
            Self::default()
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Directory {
    name: Label,
    pub addons: Vec<Listing>,
    /// What is wrong with the entries that were left out.
    pub problems: Vec<String>,
}

/// What a directory says about an addon. The package itself decides what is true,
/// except for the key it must be signed with.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Listing {
    pub id: String,
    pub name: Label,
    pub author: Label,
    pub description: Label,
    pub version: Version,
    pub permissions: Vec<Permission>,
    /// The git repository that has it.
    pub address: String,
    pub key: Key,
}

#[derive(Deserialize)]
struct Raw {
    schema: u32,
    name: Label,
    addons: Vec<Value>,
}

/// Entries that this version of MOTH cannot use are left out, not the whole list.
pub fn parse(text: &str) -> Result<Directory, String> {
    let raw: Raw = serde_json::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    if raw.schema != SCHEMA {
        return Err(format!("{FILE}: this version of MOTH only reads schema 1"));
    }
    if raw.addons.len() > MAX_ADDONS {
        return Err(format!("{FILE}: it lists more than {MAX_ADDONS} addons"));
    }
    let mut seen = HashSet::new();
    let (mut addons, mut problems) = (Vec::new(), Vec::new());
    for (at, value) in raw.addons.into_iter().enumerate() {
        let id = value["id"].as_str().unwrap_or("no id").to_owned();
        let listing = serde_json::from_value(value)
            .map_err(|e| e.to_string())
            .and_then(|listing: Listing| {
                git::check(&listing.address)?;
                if !is_addon_id(&listing.id) {
                    Err("this is not a possible id".into())
                } else if !seen.insert(listing.id.clone()) {
                    Err("it is listed twice".into())
                } else {
                    Ok(listing)
                }
            });
        match listing {
            Ok(listing) => addons.push(listing),
            Err(error) => problems.push(format!("addon {} ({id:.64}): {error}", at + 1)),
        }
    }
    Ok(Directory {
        name: raw.name,
        addons,
        problems,
    })
}

/// The list as it was last downloaded, so it can be read offline.
#[derive(Debug, Deserialize, Serialize)]
struct Saved {
    address: String,
    /// In seconds since 1970.
    fetched: u64,
    text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Fetched {
    fetched: u64,
    #[serde(flatten)]
    pub directory: Directory,
}

impl Fetched {
    /// Leaves out what is not signed with one of these keys.
    pub fn only_signed_with(mut self, keys: &[Key]) -> Self {
        let list = &mut self.directory;
        let (addons, others): (Vec<_>, Vec<_>) = std::mem::take(&mut list.addons)
            .into_iter()
            .partition(|listing| keys.contains(&listing.key));
        list.addons = addons;
        list.problems.extend(
            others
                .iter()
                .map(|listing| format!("{}: not an official key", listing.id)),
        );
        self
    }
}

/// Nothing if this directory has not been downloaded yet.
pub fn load(file: &Path, address: &str) -> Option<Fetched> {
    let saved: Saved = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    if saved.address != address {
        return None;
    }
    Some(Fetched {
        fetched: saved.fetched,
        directory: parse(&saved.text).ok()?,
    })
}

pub fn download(file: &Path, address: &str) -> Result<Fetched, String> {
    let download = git::download(address)?;
    let text = read(&download.files.join(FILE))?;
    let directory = parse(&text)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let saved = Saved {
        address: address.into(),
        fetched: now.unwrap_or_default().as_secs(),
        text,
    };
    let json = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
    write_atomic(file, &json).map_err(|e| e.to_string())?;
    Ok(Fetched {
        fetched: saved.fetched,
        directory,
    })
}

pub fn read(path: &Path) -> Result<String, String> {
    let missing = |_| format!("this is not an addon directory: it has no {FILE}");
    let mut text = String::new();
    File::open(path)
        .map_err(missing)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("{FILE}: {e}"))?;
    if text.len() as u64 > MAX_BYTES {
        return Err(format!("{FILE} is larger than 5 MB"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn bad_entries_are_left_out_and_the_rest_is_kept() {
        let entry = |changes: Value| {
            let mut entry = json!({
                "id": "lamp", "name": "Lamp", "author": "A", "description": "D", "version": "1.0.0",
                "permissions": ["notifications"], "address": "https://example.test/lamp#addon",
                "key": "0".repeat(64), "added_later": true,
            });
            for (key, value) in changes.as_object().unwrap() {
                entry[key] = value.clone();
            }
            entry
        };
        let bad = [
            json!({}),
            json!({"id": "../up"}),
            json!({"id": "a", "address": "file:///c:/x"}),
            json!({"id": "b", "address": "https://example.test/x#../up"}),
            json!({"id": "c", "key": "abc"}),
            json!({"id": "d", "permissions": ["from.the.future"]}),
            json!({"id": "e", "name": "two\nlines"}),
        ];
        let mut addons = vec![entry(json!({}))];
        addons.extend(bad.into_iter().map(entry));
        let text = json!({"schema": 1, "name": "Test", "addons": addons}).to_string();
        let directory = parse(&text).unwrap();
        assert_eq!(directory.addons.len(), 1);
        assert_eq!(directory.problems.len(), 7, "{:?}", directory.problems);
        assert!(directory.problems[0].contains("listed twice"));
        assert!(parse(&text.replace("\"schema\":1", "\"schema\":2")).is_err());
        assert!(parse("[]").is_err());
    }

    #[test]
    fn the_built_in_official_file_is_usable() {
        let text = include_str!("../../official.json");
        let official: Official = serde_json::from_str(text).unwrap();
        if !official.address.is_empty() {
            git::check(&official.address).unwrap();
            assert!(!official.keys.is_empty(), "nothing could be installed");
        }
    }

    #[test]
    fn a_saved_list_belongs_to_its_address() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("list.json");
        assert!(load(&file, "https://a.test/x").is_none());
        let saved = Saved {
            address: "https://a.test/x".into(),
            fetched: 5,
            text: r#"{"schema": 1, "name": "T", "addons": []}"#.into(),
        };
        fs::write(&file, serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(load(&file, "https://a.test/x").unwrap().fetched, 5);
        assert!(load(&file, "https://b.test/x").is_none());
        fs::write(&file, "damaged").unwrap();
        assert!(load(&file, "https://a.test/x").is_none());
    }
}
