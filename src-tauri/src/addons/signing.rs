//! Signatures of addon packages. One proves that whoever has the key signed exactly
//! these files. It says nothing about who that is, or whether the addon is any good.

use std::fmt;

use ed25519_dalek::{Signature as Bytes, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// In the addon's folder, beside `addon.json`.
pub const FILE: &str = "signature.json";
const SCHEMA: u32 = 1;
/// So that a signature for something else can never pass for one of an addon.
const PURPOSE: &str = "MOTH addon signature 1\n";
const UPDATE_PURPOSE: &str = "MOTH update signature 1\n";
/// The first line of a file with a private key.
const SECRET: &str = "MOTH addon signing key. Whoever has this can sign as you: keep it private.";

/// Paths inside a package, with their contents.
pub type Files = [(String, Vec<u8>)];

/// A public key, written as 64 hexadecimal digits.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Key([u8; 32]);

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&to_hex(&self.0))
    }
}

impl From<Key> for String {
    fn from(key: Key) -> Self {
        key.to_string()
    }
}

impl TryFrom<String> for Key {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        from_hex(&text)
            .map(Self)
            .ok_or_else(|| "a key must be 64 hexadecimal digits".into())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SignatureFile {
    schema: u32,
    key: Key,
    signature: String,
}

/// The key that signed these files, or nothing if they are not signed. A signature
/// that does not fit is an error, never the same as none.
pub fn check(files: &Files) -> Result<Option<Key>, String> {
    let Some((_, text)) = files.iter().find(|(name, _)| name == FILE) else {
        return Ok(None);
    };
    let file: SignatureFile =
        serde_json::from_slice(text).map_err(|e| format!("{FILE} is not usable: {e}"))?;
    if file.schema != SCHEMA {
        return Err(format!("{FILE} is from another version of MOTH"));
    }
    let wrong = || "its files are not the ones that were signed".to_owned();
    let signature = from_hex::<64>(&file.signature).ok_or_else(wrong)?;
    VerifyingKey::from_bytes(&file.key.0)
        .and_then(|key| key.verify_strict(&message(files), &Bytes::from_bytes(&signature)))
        .map_err(|_| wrong())?;
    Ok(Some(file.key))
}

/// Every file with its hash, in one fixed order. Paths cannot hold line breaks.
fn message(files: &Files) -> Vec<u8> {
    let mut lines: Vec<String> = files
        .iter()
        .filter(|(name, _)| name != FILE)
        .map(|(name, bytes)| format!("{}  {name}\n", to_hex(&Sha256::digest(bytes))))
        .collect();
    // By path, because the order in a folder or zip file means nothing.
    lines.sort_by(|a, b| a[64..].cmp(&b[64..]));
    format!("{PURPOSE}{}", lines.concat()).into_bytes()
}

/// A private key. It stays with the author, and MOTH itself never has one.
pub struct Secret(SigningKey);

impl Secret {
    pub fn new() -> Result<Self, String> {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|e| format!("no random numbers: {e}"))?;
        Ok(Self(SigningKey::from_bytes(&seed)))
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().map(str::trim);
        let seed = (lines.next() == Some(SECRET)).then(|| lines.next());
        seed.flatten()
            .and_then(from_hex)
            .map(|seed| Self(SigningKey::from_bytes(&seed)))
            .ok_or_else(|| "this is not a signing key made by this tool".into())
    }

    pub fn to_text(&self) -> String {
        format!("{SECRET}\n{}\n", to_hex(self.0.as_bytes()))
    }

    pub fn key(&self) -> Key {
        Key(self.0.verifying_key().to_bytes())
    }

    pub fn sign_update(&self, text: &str) -> String {
        let message = format!("{UPDATE_PURPOSE}{text}");
        to_hex(&self.0.sign(message.as_bytes()).to_bytes())
    }

    /// The contents of `signature.json` for these files.
    pub fn sign(&self, files: &Files) -> Result<String, String> {
        let file = SignatureFile {
            schema: SCHEMA,
            key: self.key(),
            signature: to_hex(&self.0.sign(&message(files)).to_bytes()),
        };
        let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        Ok(text + "\n")
    }
}

/// Whether this key signed this text as an update of MOTH.
pub fn is_signed_update(key: &Key, text: &str, signature: &str) -> bool {
    let Some(signature) = from_hex::<64>(signature) else {
        return false;
    };
    let message = format!("{UPDATE_PURPOSE}{text}");
    VerifyingKey::from_bytes(&key.0).is_ok_and(|key| {
        key.verify_strict(message.as_bytes(), &Bytes::from_bytes(&signature))
            .is_ok()
    })
}

/// Whether a file is somebody's private key, which must never be in a package.
pub fn is_secret(bytes: &[u8]) -> bool {
    bytes.starts_with(SECRET.as_bytes())
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    // Only one way to write a key, so that two can be compared as text.
    let valid = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if text.len() != 2 * N || !text.bytes().all(valid) {
        return None;
    }
    let mut bytes = [0; N];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * at..2 * at + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Owned = Vec<(String, Vec<u8>)>;

    fn files(list: &[(&str, &str)]) -> Owned {
        let owned = |(name, text): &(&str, &str)| ((*name).into(), text.as_bytes().to_vec());
        list.iter().map(owned).collect()
    }

    fn signed(list: &[(&str, &str)], secret: &Secret) -> Owned {
        let mut files = files(list);
        let signature = secret.sign(&files).unwrap();
        files.push((FILE.into(), signature.into_bytes()));
        files
    }

    #[test]
    fn a_signature_fits_only_the_files_that_were_signed() {
        let secret = Secret::new().unwrap();
        let plain = files(&[("a.js", "1"), ("b.js", "2")]);
        assert_eq!(check(&plain), Ok(None));
        let good = signed(&[("a.js", "1"), ("b.js", "2")], &secret);
        assert_eq!(check(&good), Ok(Some(secret.key())));
        let mut other_order = good.clone();
        other_order.reverse();
        assert_eq!(check(&other_order), Ok(Some(secret.key())));

        let change = |change: &dyn Fn(&mut Owned)| {
            let mut files = good.clone();
            change(&mut files);
            check(&files)
        };
        assert!(change(&|f| f[0].1 = b"3".to_vec()).is_err());
        assert!(change(&|f| f[0].0 = "c.js".into()).is_err());
        assert!(change(&|f| drop(f.remove(1))).is_err());
        assert!(change(&|f| f.push(("new.js".into(), vec![]))).is_err());
        assert!(change(&|f| f[2].1 = b"{}".to_vec()).is_err());
        // Someone else's key with this signature.
        let other = Secret::new().unwrap().key().to_string();
        let swap = |f: &mut Owned| {
            let text = String::from_utf8(f[2].1.clone()).unwrap();
            f[2].1 = text.replace(&secret.key().to_string(), &other).into_bytes();
        };
        assert!(change(&swap).is_err());
    }

    #[test]
    fn keys_survive_being_written_down() {
        let secret = Secret::new().unwrap();
        let text = secret.to_text();
        assert!(is_secret(text.as_bytes()));
        assert_eq!(Secret::read(&text).unwrap().key(), secret.key());
        assert!(Secret::read("something else").is_err());
        let key = secret.key().to_string();
        assert_eq!(Key::try_from(key.clone()), Ok(secret.key()));
        assert!(Key::try_from(key[1..].to_owned()).is_err());
        assert!(Key::try_from("G".repeat(64)).is_err());
    }
}
