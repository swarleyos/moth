//! Theme packages: folders of JSON files describing how MOTH looks.
//!
//! Themes are data only. Every value is checked here, so a theme cannot add
//! CSS, load a file or reach the network. The format is in `docs/themes.md`.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{Problem, config::write_atomic, names};

const SCHEMA: u32 = 1;
const FILES: [&str; 5] = [
    "theme.json",
    "colors.json",
    "typography.json",
    "components.json",
    "terminal.json",
];
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_NAME_CHARS: usize = 80;
/// Its values fill in whatever another theme leaves out.
const DEFAULT_ID: &str = "default";
/// The same for the terminal colours of light themes: colours meant for a dark
/// background cannot be read on a light one.
const LIGHT_ID: &str = "paper";

macro_rules! built_in {
    ($id:literal, $($file:literal),+) => {
        ($id, &[$(($file, include_str!(concat!("../../../themes/", $id, "/", $file)))),+])
    };
}

type BuiltIn = (&'static str, &'static [(&'static str, &'static str)]);

const BUILT_IN: &[BuiltIn] = &[
    built_in!(
        "default",
        "theme.json",
        "colors.json",
        "typography.json",
        "components.json",
        "terminal.json"
    ),
    built_in!("paper", "theme.json", "colors.json", "terminal.json"),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Theme {
    /// The folder name, used in settings.toml.
    id: String,
    /// Whether it comes with MOTH and cannot be changed.
    built_in: bool,
    #[serde(flatten)]
    info: Info,
    colors: Colors,
    typography: Typography,
    components: Components,
    terminal: TerminalColors,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Info {
    #[serde(skip_serializing)]
    schema: u32,
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    appearance: Appearance,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Appearance {
    Dark,
    Light,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Colors {
    background: Color,
    background_raised: Color,
    background_hover: Color,
    background_selected: Color,
    foreground: Color,
    foreground_strong: Color,
    foreground_muted: Color,
    border: Color,
    accent: Color,
    danger: Color,
    focus: Color,
    top_bar_background: Color,
    status_bar_background: Color,
    tab_active_background: Color,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct TerminalColors {
    // Left out, these follow the theme's other colours.
    background: Option<Color>,
    foreground: Option<Color>,
    cursor: Option<Color>,
    selection: Option<Color>,
    black: Color,
    red: Color,
    green: Color,
    yellow: Color,
    blue: Color,
    magenta: Color,
    cyan: Color,
    white: Color,
    bright_black: Color,
    bright_red: Color,
    bright_green: Color,
    bright_yellow: Color,
    bright_blue: Color,
    bright_magenta: Color,
    bright_cyan: Color,
    bright_white: Color,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Typography {
    font_families: Vec<FontFamily>,
    line_height: Ratio<10, 25>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Components {
    /// Multiplies every gap and padding.
    spacing: Ratio<5, 20>,
    /// Pixels.
    border_width: Ratio<0, 40>,
    border_radius: Ratio<0, 160>,
    /// Never zero: keyboard focus must stay visible.
    focus_width: Ratio<10, 40>,
}

/// A colour written as `#rgb`, `#rrggbb` or `#rrggbbaa`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "String")]
struct Color(String);

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let valid = text.strip_prefix('#').is_some_and(|hex| {
            matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
        });
        if valid {
            Ok(Self(text))
        } else {
            Err(format!("{text:?} is not a colour such as \"#d9a441\""))
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "String")]
struct FontFamily(String);

impl TryFrom<String> for FontFamily {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let valid = !text.trim().is_empty()
            && text.chars().count() <= MAX_NAME_CHARS
            && text
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'));
        if valid {
            Ok(Self(text))
        } else {
            Err(format!("{text:?} is not a font name"))
        }
    }
}

/// A number between `MIN` and `MAX` tenths.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "f64")]
struct Ratio<const MIN: u32, const MAX: u32>(f64);

impl<const MIN: u32, const MAX: u32> TryFrom<f64> for Ratio<MIN, MAX> {
    type Error = String;

    fn try_from(value: f64) -> Result<Self, String> {
        let (min, max) = (f64::from(MIN) / 10.0, f64::from(MAX) / 10.0);
        if (min..=max).contains(&value) {
            Ok(Self(value))
        } else {
            Err(format!("{value} is outside {min}-{max}"))
        }
    }
}

pub struct ThemeList {
    pub available: Vec<Theme>,
    pub problems: Vec<Problem>,
}

/// Loads the built-in themes, then the user's. A broken theme is reported and left out.
pub fn load_all(folder: &Path) -> ThemeList {
    let mut available: Vec<Theme> = BUILT_IN
        .iter()
        .map(|(id, files)| {
            let read = |name: &str| {
                let found = files.iter().find(|(file, _)| *file == name);
                Ok(found.map(|(_, text)| (*text).to_owned()))
            };
            parse(id, read).expect("built-in themes are valid; see the tests")
        })
        .collect();

    let mut problems = Vec::new();
    let mut report = |file: String, message: String| {
        tracing::warn!(%file, %message, "theme problem");
        problems.push(Problem { file, message });
    };
    let folders = match user_themes(folder) {
        Ok(folders) => folders,
        Err(error) => {
            report(
                "themes".into(),
                format!("could not read the folder: {error}"),
            );
            Vec::new()
        }
    };
    for path in folders {
        let id = path.file_name().unwrap_or_default().to_string_lossy();
        let result = if available.iter().any(|theme| theme.id == id) {
            Err((
                "theme.json".into(),
                "a built-in theme has this name; rename the folder".into(),
            ))
        } else {
            parse(&id, |name| read(&path.join(name)))
        };
        match result {
            Ok(theme) => available.push(theme),
            Err((file, message)) => report(format!("themes/{id}/{file}"), message),
        }
    }
    ThemeList {
        available,
        problems,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Imported {
    Done {
        id: String,
    },
    /// Nothing has changed. Replacing needs the user's agreement.
    Exists {
        name: String,
    },
}

/// Checks a theme in a folder or zip file, and adds it to the user's.
pub fn import(folder: &Path, from: &str, replace: bool) -> Result<Imported, String> {
    // Windows' "Copy as path" adds quotes.
    let from = Path::new(from.trim().trim_matches('"'));
    if !from.is_absolute() {
        return Err("give the full path of a theme's folder or .zip file".into());
    }
    let fail = |e: io::Error| format!("could not open {}: {e}", from.display());
    let files = if fs::metadata(from).map_err(fail)?.is_dir() {
        FILES
            .iter()
            .filter_map(|name| read(&from.join(name)).transpose().map(|text| (*name, text)))
            .map(|(name, text)| Ok((name, text.map_err(|e| format!("{name}: {e}"))?)))
            .collect::<Result<Vec<_>, String>>()?
    } else {
        unzip(File::open(from).map_err(fail)?)?
    };
    if !files.iter().any(|(name, _)| *name == "theme.json") {
        return Err("this is not a theme: it has no theme.json".into());
    }
    let find = |name: &str| {
        Ok(files
            .iter()
            .find(|(file, _)| *file == name)
            .map(|(_, text)| text.clone()))
    };
    let theme = parse("", find).map_err(|(file, message)| format!("{file}: {message}"))?;
    let id = match slug(&theme.info.name) {
        id if is_built_in(&id) => format!("{id}-theme"),
        id => id,
    };
    let target = folder.join(&id);
    if target.exists() && !replace {
        return Ok(Imported::Exists {
            name: theme.info.name,
        });
    }
    for name in FILES {
        match files.iter().find(|(file, _)| *file == name) {
            Some((_, text)) => write_atomic(&target.join(name), text).map_err(|e| e.to_string())?,
            None => remove_file(&target.join(name))?,
        }
    }
    Ok(Imported::Done { id })
}

/// The theme's files, at the top of the archive or in its only folder. Nothing
/// else is read, and names in the archive are never used for writing.
fn unzip(file: File) -> Result<Vec<(&'static str, String)>, String> {
    let fail = |e: zip::result::ZipError| format!("this is not a usable zip file: {e}");
    let mut archive = zip::ZipArchive::new(file).map_err(fail)?;
    let mut found: Vec<(&str, String)> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(fail)?;
        let path = entry.name().map_err(fail)?.replace('\\', "/");
        let name = match path.split('/').collect::<Vec<_>>()[..] {
            [name] | [_, name] => name,
            _ => continue,
        };
        let Some(name) = FILES.into_iter().find(|file| *file == name) else {
            continue;
        };
        if found.iter().any(|(other, _)| *other == name) {
            return Err(format!("{name} is in it twice"));
        }
        let mut text = String::new();
        entry
            .take(MAX_FILE_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{name}: {e}"))?;
        if text.len() as u64 > MAX_FILE_BYTES {
            return Err(format!("{name}: the file is too large"));
        }
        found.push((name, text));
    }
    Ok(found)
}

/// Writes a theme as a zip file with nothing left out, and never over another file.
pub fn export(folder: &Path, id: &str, to: &Path) -> Result<PathBuf, String> {
    let theme = find(folder, id)?;
    let path = free(|n| to.join(format!("{}{n}.zip", slug(&theme.info.name))));
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        fs::create_dir_all(to)?;
        let mut zip = zip::ZipWriter::new(File::create_new(&path)?);
        for (name, value) in theme.files() {
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(format!("{}/{name}", slug(&theme.info.name)), options)?;
            zip.write_all(serde_json::to_string_pretty(&value)?.as_bytes())?;
        }
        zip.finish()?.sync_all()?;
        Ok(())
    };
    write().map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path)
}

/// Makes a theme of the user's own from any other. Returns its id.
pub fn copy(folder: &Path, id: &str) -> Result<String, String> {
    let mut theme = find(folder, id)?;
    let name: String = theme.info.name.chars().take(MAX_NAME_CHARS - 5).collect();
    theme.info.name = format!("{name} copy");
    let start = slug(&theme.info.name);
    let path = free(|n| folder.join(format!("{start}{n}")));
    theme.write(&path)?;
    Ok(path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into())
}

/// Saves a changed theme over one of the user's own.
pub fn save(folder: &Path, id: &str, theme: &Value) -> Result<(), String> {
    find_own(folder, id)?;
    let part = |name: &str| {
        let value = match name {
            "theme.json" => {
                let mut info = theme.as_object().cloned().unwrap_or_default();
                info.insert("schema".into(), SCHEMA.into());
                Some(Value::Object(info))
            }
            _ => theme.get(name.trim_end_matches(".json")).cloned(),
        };
        Ok(value.map(|value| value.to_string()))
    };
    let theme = parse(id, part).map_err(|(_, message)| message)?;
    theme.write(&folder.join(id))
}

/// Deletes one of the user's own themes, but nothing else they keep in its folder.
pub fn remove(folder: &Path, id: &str) -> Result<(), String> {
    find_own(folder, id)?;
    for name in FILES {
        remove_file(&folder.join(id).join(name))?;
    }
    // Fails if there is something else in it.
    let _ = fs::remove_dir(folder.join(id));
    Ok(())
}

fn find(folder: &Path, id: &str) -> Result<Theme, String> {
    let mut themes = load_all(folder).available.into_iter();
    themes
        .find(|theme| theme.id == id)
        .ok_or_else(|| format!("there is no theme called {id:?}"))
}

fn find_own(folder: &Path, id: &str) -> Result<Theme, String> {
    let theme = find(folder, id)?;
    if theme.built_in {
        Err("the themes that come with MOTH cannot be changed".into())
    } else {
        Ok(theme)
    }
}

fn remove_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("could not delete {}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// The first path that is not taken: with nothing added, then "-2", "-3" and so on.
fn free(path: impl Fn(&str) -> PathBuf) -> PathBuf {
    let numbers = (2..).map(|n| format!("-{n}"));
    let mut paths = std::iter::once(String::new())
        .chain(numbers)
        .map(|n| path(&n));
    paths.find(|path| !path.exists()).unwrap_or_default()
}

/// A folder name for a theme: "My Theme!" becomes "my-theme".
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let slug: String = words.join("-").chars().take(40).collect();
    if names::check(&slug).is_ok() {
        slug
    } else {
        "theme".into()
    }
}

impl Theme {
    fn files(&self) -> [(&'static str, Value); 5] {
        let mut info = json!(self.info);
        info["schema"] = SCHEMA.into();
        [
            ("theme.json", info),
            ("colors.json", json!(self.colors)),
            ("typography.json", json!(self.typography)),
            ("components.json", json!(self.components)),
            ("terminal.json", json!(self.terminal)),
        ]
    }

    /// Keeps keys in the files that this version of MOTH does not know.
    fn write(&self, folder: &Path) -> Result<(), String> {
        for (name, value) in self.files() {
            let path = folder.join(name);
            let old = read(&path).map_err(|e| e.to_string())?;
            let mut merged: Map<String, Value> = old
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            merged.extend(value.as_object().cloned().unwrap_or_default());
            // Left out means that it follows another colour.
            merged.retain(|_, value| !value.is_null());
            let text = serde_json::to_string_pretty(&merged).map_err(|e| e.to_string())?;
            write_atomic(&path, &text).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Folders holding a theme.json, in name order. Creates `folder` so it is easy to find.
fn user_themes(folder: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(folder)?;
    let mut found: Vec<PathBuf> = fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.join("theme.json").is_file())
        .collect();
    found.sort();
    Ok(found)
}

fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::metadata(path) {
        Ok(data) if data.len() > MAX_FILE_BYTES => Err(io::Error::other("the file is too large")),
        Ok(_) => fs::read_to_string(path).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The file a problem is in, and what the problem is.
type Fault = (String, String);

fn parse(id: &str, read: impl Fn(&str) -> io::Result<Option<String>>) -> Result<Theme, Fault> {
    let info: Info = part(&read, "theme.json", None)?;
    let fault = |message: String| ("theme.json".to_owned(), message);
    if info.schema != SCHEMA {
        return Err(fault(format!(
            "this theme uses format {}, but this version of MOTH reads format {SCHEMA}",
            info.schema
        )));
    }
    if info.name.trim().is_empty() || info.name.chars().count() > MAX_NAME_CHARS {
        return Err(fault(format!(
            "name must have 1-{MAX_NAME_CHARS} characters"
        )));
    }
    let terminal_base = match info.appearance {
        Appearance::Dark => DEFAULT_ID,
        Appearance::Light => LIGHT_ID,
    };
    let default_file = |name| built_in_file(DEFAULT_ID, name);
    Ok(Theme {
        id: id.into(),
        built_in: is_built_in(id),
        info,
        terminal: part(
            &read,
            "terminal.json",
            built_in_file(terminal_base, "terminal.json"),
        )?,
        colors: part(&read, "colors.json", default_file("colors.json"))?,
        typography: part(&read, "typography.json", default_file("typography.json"))?,
        components: part(&read, "components.json", default_file("components.json"))?,
    })
}

fn is_built_in(id: &str) -> bool {
    BUILT_IN.iter().any(|(built_in, _)| *built_in == id)
}

fn built_in_file(theme: &str, name: &str) -> Option<&'static str> {
    let (_, files) = BUILT_IN.iter().find(|(id, _)| *id == theme)?;
    files
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, text)| *text)
}

/// Reads one file, taking anything it leaves out from `fallback`.
fn part<T: for<'de> Deserialize<'de>>(
    read: &impl Fn(&str) -> io::Result<Option<String>>,
    name: &str,
    fallback: Option<&str>,
) -> Result<T, Fault> {
    let fault = |message: String| (name.to_owned(), message);
    let given = read(name).map_err(|e| fault(e.to_string()))?;
    let mut merged = serde_json::Map::new();
    for text in [fallback, given.as_deref()].into_iter().flatten() {
        match serde_json::from_str(text).map_err(|e| fault(e.to_string()))? {
            Value::Object(values) => merged.extend(values),
            _ => return Err(fault("must contain a JSON object".into())),
        }
    }
    serde_json::from_value(Value::Object(merged)).map_err(|e| fault(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(folder: &Path, theme: &str, file: &str, text: &str) {
        fs::create_dir_all(folder.join(theme)).unwrap();
        fs::write(folder.join(theme).join(file), text).unwrap();
    }

    const INFO: &str = r#"{"schema": 1, "name": "Mine", "appearance": "dark"}"#;

    #[test]
    fn built_in_themes_load() {
        let folder = tempfile::tempdir().unwrap();
        let list = load_all(&folder.path().join("themes"));
        assert!(list.problems.is_empty());
        let ids: Vec<_> = list
            .available
            .iter()
            .map(|theme| theme.id.as_str())
            .collect();
        assert_eq!(ids, ["default", "paper"]);
        assert_ne!(list.available[0].colors, list.available[1].colors);
    }

    #[test]
    fn a_theme_can_set_only_what_it_changes() {
        let folder = tempfile::tempdir().unwrap();
        put(folder.path(), "mine", "theme.json", INFO);
        put(
            folder.path(),
            "mine",
            "colors.json",
            r##"{"accent": "#0f0", "later": 1}"##,
        );
        let list = load_all(folder.path());
        assert!(list.problems.is_empty(), "{:?}", list.problems);
        let (base, mine) = (&list.available[0], &list.available[2]);
        assert_eq!(mine.colors.accent.0, "#0f0");
        assert_eq!(mine.colors.background, base.colors.background);
        assert_eq!(mine.components, base.components);
    }

    #[test]
    fn terminal_colours_suit_the_appearance() {
        let folder = tempfile::tempdir().unwrap();
        put(
            folder.path(),
            "day",
            "theme.json",
            &INFO.replace("dark", "light"),
        );
        put(folder.path(), "night", "theme.json", INFO);
        put(
            folder.path(),
            "night",
            "terminal.json",
            r##"{"red": "#f00"}"##,
        );
        let list = load_all(folder.path());
        let [dark, light, day, night] = &list.available[..] else {
            panic!("{:?}", list.problems);
        };
        assert_eq!(day.terminal, light.terminal);
        assert_eq!(night.terminal.red.0, "#f00");
        assert_eq!(night.terminal.blue, dark.terminal.blue);
    }

    #[test]
    fn bad_themes_are_reported_and_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let cases = [
            (
                "a-css",
                "colors.json",
                r#"{"accent": "red; } body { display: none"}"#,
            ),
            (
                "b-url",
                "colors.json",
                r#"{"background": "url(https://example.com)"}"#,
            ),
            (
                "c-font",
                "typography.json",
                r#"{"font_families": ["x\", url(y)"]}"#,
            ),
            ("d-focus", "components.json", r#"{"focus_width": 0}"#),
            ("e-json", "colors.json", "nope"),
            ("f-array", "colors.json", "[]"),
        ];
        for (theme, file, text) in cases {
            put(folder.path(), theme, "theme.json", INFO);
            put(folder.path(), theme, file, text);
        }
        put(
            folder.path(),
            "g-schema",
            "theme.json",
            &INFO.replace('1', "2"),
        );
        put(folder.path(), "paper", "theme.json", INFO);
        fs::create_dir(folder.path().join("not-a-theme")).unwrap();

        let list = load_all(folder.path());
        assert_eq!(list.available.len(), BUILT_IN.len());
        let files: Vec<_> = list.problems.iter().map(|p| p.file.as_str()).collect();
        let mut expected: Vec<_> = cases
            .map(|(id, file, _)| format!("themes/{id}/{file}"))
            .into();
        expected.extend([
            "themes/g-schema/theme.json".into(),
            "themes/paper/theme.json".into(),
        ]);
        assert_eq!(files, expected);
    }

    #[test]
    fn oversized_files_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        put(folder.path(), "big", "theme.json", INFO);
        let text = " ".repeat(MAX_FILE_BYTES as usize + 1);
        put(folder.path(), "big", "colors.json", &text);
        assert_eq!(load_all(folder.path()).problems.len(), 1);
    }

    #[test]
    fn own_themes_are_copied_changed_shared_and_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let (themes, out) = (temp.path().join("themes"), temp.path().join("out"));
        assert_eq!(copy(&themes, "paper").unwrap(), "paper-copy");
        assert_eq!(copy(&themes, "paper").unwrap(), "paper-copy-2");
        put(&themes, "paper-copy", "notes.txt", "keep");
        put(&themes, "paper-copy", "typography.json", r#"{"later": 1}"#);

        let mut changed = serde_json::to_value(find(&themes, "paper-copy").unwrap()).unwrap();
        changed["name"] = "Mine / 1".into();
        changed["colors"]["accent"] = "#123456".into();
        save(&themes, "paper-copy", &changed).unwrap();
        let saved = find(&themes, "paper-copy").unwrap();
        assert_eq!(
            (saved.info.name.as_str(), saved.colors.accent.0.as_str()),
            ("Mine / 1", "#123456")
        );
        let typography = fs::read_to_string(themes.join("paper-copy/typography.json")).unwrap();
        assert!(typography.contains("later"));
        changed["colors"]["accent"] = "red; }".into();
        assert!(save(&themes, "paper-copy", &changed).is_err());
        assert_eq!(find(&themes, "paper-copy").unwrap(), saved);
        for id in ["default", "../themes", "nope"] {
            assert!(
                save(&themes, id, &changed).is_err() && remove(&themes, id).is_err(),
                "{id}"
            );
        }

        let first = export(&themes, "paper-copy", &out).unwrap();
        let second = export(&themes, "paper-copy", &out).unwrap();
        assert_eq!(
            (first, second.clone()),
            (out.join("mine-1.zip"), out.join("mine-1-2.zip"))
        );
        let bring = |replace| import(&themes, second.to_str().unwrap(), replace).unwrap();
        assert_eq!(
            bring(false),
            Imported::Done {
                id: "mine-1".into()
            }
        );
        assert_eq!(
            bring(false),
            Imported::Exists {
                name: "Mine / 1".into()
            }
        );
        assert_eq!(
            bring(true),
            Imported::Done {
                id: "mine-1".into()
            }
        );
        assert_eq!(find(&themes, "mine-1").unwrap().colors, saved.colors);

        remove(&themes, "paper-copy").unwrap();
        assert_eq!(fs::read_dir(themes.join("paper-copy")).unwrap().count(), 1);
        remove(&themes, "mine-1").unwrap();
        assert!(!themes.join("mine-1").exists());
    }

    #[test]
    fn imports_only_checked_theme_files() {
        let temp = tempfile::tempdir().unwrap();
        let themes = temp.path().join("themes");
        let zip = |files: &[(&str, &str)]| {
            let path = temp.path().join("t.zip");
            let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
            for (name, text) in files {
                writer
                    .start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(text.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
            import(&themes, path.to_str().unwrap(), false)
        };
        let big = " ".repeat(MAX_FILE_BYTES as usize + 1);
        for (files, reason) in [
            (vec![("a.txt", "x")], "no theme.json"),
            (
                vec![
                    ("theme.json", INFO),
                    ("colors.json", r#"{"accent": "url(x)"}"#),
                ],
                "colors.json",
            ),
            (vec![("theme.json", INFO), ("x/theme.json", INFO)], "twice"),
            (
                vec![("theme.json", INFO), ("colors.json", &big)],
                "too large",
            ),
        ] {
            let error = zip(&files).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
        assert!(!themes.exists());
        let default = INFO.replace("Mine", "Default");
        let done = zip(&[
            ("x/theme.json", default.as_str()),
            ("../evil.txt", "x"),
            ("x/run.js", "x"),
        ]);
        assert_eq!(
            done,
            Ok(Imported::Done {
                id: "default-theme".into()
            })
        );
        assert_eq!(
            fs::read_dir(themes.join("default-theme")).unwrap().count(),
            1
        );
        assert!(!temp.path().join("evil.txt").exists());
        assert!(import(&themes, "relative", false).is_err());
    }
}
