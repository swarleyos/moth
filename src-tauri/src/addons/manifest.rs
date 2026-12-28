//! `addon.json`: what an addon is, what it adds to MOTH and what it asks for.
//! The format is documented in `docs/addons.md`.

use std::{collections::HashSet, path::Path};

use crate::core::names::is_safe_path;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Changes only when existing addons would break. Additions keep the number, and
/// addons ask for them with `minimum_moth_version`.
pub const API_VERSION: &str = "1";
pub const FILE: &str = "addon.json";
const MAX_ID_CHARS: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: Label,
    pub version: Version,
    pub author: Label,
    pub description: Label,
    api_version: String,
    #[serde(default)]
    minimum_moth_version: Option<Version>,
    /// The script to run, inside the addon's folder.
    pub entry: String,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub tabs: Vec<Tab>,
    #[serde(default)]
    pub commands: Vec<Command>,
    #[serde(default)]
    keybinds: Vec<Keybind>,
    #[serde(default)]
    pub settings: Vec<Setting>,
}

/// Each one is asked for, granted and checked separately.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Permission {
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "clipboard.read")]
    ClipboardRead,
    #[serde(rename = "clipboard.write")]
    ClipboardWrite,
    #[serde(rename = "files.list")]
    ListFiles,
    #[serde(rename = "audio.play")]
    PlayAudio,
    #[serde(rename = "images.convert")]
    ConvertImages,
    #[serde(rename = "mouse.click")]
    ClickMouse,
    #[serde(rename = "programs.open")]
    OpenPrograms,
    #[serde(rename = "shortcuts.global")]
    GlobalShortcuts,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub id: String,
    pub version: VersionReq,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub id: String,
    title: Label,
    /// Makes it a bar below every tab instead, shown while the user has turned on
    /// the setting with this key.
    #[serde(default)]
    bar: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub id: String,
    title: Label,
    /// Whether its shortcut should also work in other programs, if the user allows it.
    #[serde(default)]
    everywhere: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Keybind {
    command: String,
    keys: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Setting {
    pub key: String,
    label: Label,
    #[serde(flatten)]
    kind: SettingKind,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SettingKind {
    Toggle {
        default: bool,
    },
    Text {
        default: String,
    },
    Number {
        default: i32,
        min: i32,
        max: i32,
    },
    Choice {
        default: String,
        options: Vec<Choice>,
    },
    /// The user has to choose it, so it has no default.
    Folder,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    value: String,
    label: Label,
}

/// Short text shown to the user: one line, with nothing that can disguise it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "String")]
pub struct Label(String);

impl TryFrom<String> for Label {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        // These reorder the text around them, so a name could read as another one.
        let disguises = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}');
        let valid = !text.trim().is_empty()
            && text.chars().count() <= 200
            && !text.chars().any(|c| c.is_control() || disguises(c));
        if valid {
            Ok(Self(text))
        } else {
            Err(format!("{text:?} must be one line of 1-200 characters"))
        }
    }
}

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Setting {
    pub fn default_value(&self) -> Value {
        match &self.kind {
            SettingKind::Toggle { default } => (*default).into(),
            SettingKind::Number { default, .. } => (*default).into(),
            SettingKind::Text { default } | SettingKind::Choice { default, .. } => {
                default.as_str().into()
            }
            SettingKind::Folder => "".into(),
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self.kind, SettingKind::Folder)
    }

    pub fn accepts(&self, value: &Value) -> bool {
        match &self.kind {
            SettingKind::Toggle { .. } => value.is_boolean(),
            SettingKind::Text { .. } => value.as_str().is_some_and(|text| text.len() <= 10_000),
            SettingKind::Number { min, max, .. } => value
                .as_i64()
                .is_some_and(|n| (i64::from(*min)..=i64::from(*max)).contains(&n)),
            SettingKind::Choice { options, .. } => {
                options.iter().any(|option| *value == option.value)
            }
            SettingKind::Folder => value
                .as_str()
                .is_some_and(|path| path.is_empty() || Path::new(path).is_absolute()),
        }
    }
}

impl Manifest {
    /// Checks everything that can be checked without the addon's other files.
    pub fn parse(text: &str, moth: &Version) -> Result<Self, String> {
        // Versions first: the rest of a newer format may not make sense here.
        let json: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        match json.get("api_version").and_then(Value::as_str) {
            Some(API_VERSION) => {}
            Some(other) => {
                return Err(format!(
                    "this addon uses addon API {other}, but this version of MOTH has API {API_VERSION}"
                ));
            }
            None => return Err(format!("api_version must be \"{API_VERSION}\"")),
        }
        if let Some(minimum) = json.get("minimum_moth_version").and_then(Value::as_str) {
            let minimum =
                Version::parse(minimum).map_err(|e| format!("minimum_moth_version: {e}"))?;
            if minimum > *moth {
                return Err(format!(
                    "this addon needs MOTH {minimum} or later, and this is {moth}"
                ));
            }
        }
        let manifest: Self = serde_json::from_value(json).map_err(|e| e.to_string())?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), String> {
        if !is_addon_id(&self.id) {
            return Err(format!(
                "id {:?} must be lower-case words joined by hyphens, such as \"my-addon\"",
                self.id
            ));
        }
        if !self.entry.ends_with(".js") || !is_safe_path(&self.entry) {
            return Err(format!(
                "entry {:?} must be a .js file in the addon",
                self.entry
            ));
        }
        unique("permissions", self.permissions.iter())?;
        unique("dependencies", self.dependencies.iter().map(|d| &d.id))?;
        for (list, ids) in [
            (
                "tabs",
                self.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ),
            (
                "commands",
                self.commands.iter().map(|c| c.id.as_str()).collect(),
            ),
            (
                "settings",
                self.settings.iter().map(|s| s.key.as_str()).collect(),
            ),
        ] {
            if let Some(bad) = ids.iter().find(|id| !is_name(id)) {
                return Err(format!(
                    "{list}: {bad:?} may only use a-z, 0-9, hyphens and underscores"
                ));
            }
            unique(list, ids.iter())?;
        }
        for keybind in &self.keybinds {
            if !self.has_command(&keybind.command) {
                return Err(format!(
                    "keybinds: there is no command {:?}",
                    keybind.command
                ));
            }
        }
        unique("keybinds", self.keybinds.iter().map(|k| &k.command))?;
        for key in self.tabs.iter().filter_map(|tab| tab.bar.as_deref()) {
            self.check_bar(key)?;
        }
        for setting in &self.settings {
            if let SettingKind::Choice { options, .. } = &setting.kind {
                unique("options", options.iter().map(|o| &o.value))?;
            }
            if !setting.accepts(&setting.default_value()) {
                return Err(format!(
                    "settings: the default of {:?} is not allowed",
                    setting.key
                ));
            }
        }
        Ok(())
    }

    fn check_bar(&self, key: &str) -> Result<(), String> {
        let mut settings = self.settings.iter();
        // Off by default, because it takes room from everything else in MOTH.
        let off = SettingKind::Toggle { default: false };
        if settings.any(|setting| setting.key == key && setting.kind == off) {
            Ok(())
        } else {
            Err(format!(
                "tabs: the bar needs a toggle setting {key:?} that is off by default"
            ))
        }
    }

    pub fn has_command(&self, id: &str) -> bool {
        self.commands.iter().any(|command| command.id == id)
    }

    pub fn works_everywhere(&self, command: &str) -> bool {
        let mut commands = self.commands.iter();
        commands.any(|known| known.id == command && known.everywhere)
    }

    /// Whether it lists this tab or bar.
    pub fn has_tab(&self, id: &str) -> bool {
        self.tabs.iter().any(|tab| tab.id == id)
    }

    /// Whether this is a tab that MOTH can go to, and not a bar.
    pub fn can_open_tab(&self, id: &str) -> bool {
        let mut tabs = self.tabs.iter();
        tabs.any(|tab| tab.id == id && tab.bar.is_none())
    }
}

fn unique<T: Eq + std::hash::Hash>(
    list: &str,
    items: impl Iterator<Item = T>,
) -> Result<(), String> {
    let mut seen = HashSet::new();
    for item in items {
        if !seen.insert(item) {
            return Err(format!("{list} lists something twice"));
        }
    }
    Ok(())
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_ID_CHARS
        && text
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}

/// IDs become folder names, so they must be safe ones on every system.
pub fn is_addon_id(text: &str) -> bool {
    is_name(text)
        && !text.contains('_')
        && text.split('-').all(|word| !word.is_empty())
        && is_safe_path(text)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn parse(changes: Value) -> Result<Manifest, String> {
        let mut json = json!({
            "id": "test", "name": "Test", "version": "1.0.0", "author": "A", "description": "D",
            "api_version": "1", "entry": "main.js",
            "commands": [{"id": "go", "title": "Go"}],
            "settings": [
                {"key": "step", "label": "Step", "type": "number", "default": 1, "min": 1, "max": 9},
                {"key": "mode", "label": "Mode", "type": "choice", "default": "a",
                 "options": [{"value": "a", "label": "A"}]},
            ],
        });
        for (key, value) in changes.as_object().unwrap() {
            json[key] = value.clone();
        }
        Manifest::parse(&json.to_string(), &Version::new(0, 1, 0))
    }

    #[test]
    fn a_valid_manifest_loads() {
        let manifest = parse(json!({"permissions": ["clipboard.read"]})).unwrap();
        assert_eq!(manifest.permissions, [Permission::ClipboardRead]);
        let [step, mode] = &manifest.settings[..] else {
            panic!()
        };
        assert!(step.accepts(&json!(9)) && !step.accepts(&json!(10)) && !step.accepts(&json!("2")));
        assert!(mode.accepts(&json!("a")) && !mode.accepts(&json!("b")));
    }

    #[test]
    fn a_bar_needs_a_setting_that_starts_off() {
        let bar = |setting: Value| {
            let tabs =
                json!([{"id": "main", "title": "M"}, {"id": "bar", "title": "B", "bar": "docked"}]);
            parse(json!({"tabs": tabs, "settings": [setting]}))
        };
        let toggle = |default: bool| json!({"key": "docked", "label": "D", "type": "toggle", "default": default});
        let manifest = bar(toggle(false)).unwrap();
        assert!(manifest.has_tab("bar") && !manifest.can_open_tab("bar"));
        assert!(manifest.can_open_tab("main"));
        assert!(bar(toggle(true)).unwrap_err().contains("off by default"));
        let other = json!({"key": "docked", "label": "D", "type": "text", "default": ""});
        assert!(bar(other).is_err());
    }

    #[test]
    fn versions_are_checked_before_anything_else() {
        let newer = json!({"api_version": "2", "permissions": {"new": "format"}});
        assert!(parse(newer).unwrap_err().contains("addon API 2"));
        let error = parse(json!({"minimum_moth_version": "9.0.0"})).unwrap_err();
        assert!(error.contains("needs MOTH 9.0.0"));
        assert!(parse(json!({"minimum_moth_version": "0.1.0"})).is_ok());
    }

    #[test]
    fn mistakes_and_tricks_are_refused() {
        for (changes, expected) in [
            (json!({"id": "../up"}), "id"),
            (json!({"id": "con"}), "id"),
            (json!({"entry": "../../evil.js"}), "entry"),
            (json!({"entry": "C:/evil.js"}), "entry"),
            (json!({"name": "two\nlines"}), "one line"),
            (json!({"name": "safe\u{202e}txt"}), "one line"),
            (json!({"permissions": ["shell"]}), "shell"),
            (
                json!({"permissions": ["notifications", "notifications"]}),
                "twice",
            ),
            (json!({"tabs": [{"id": "A B", "title": "x"}]}), "tabs"),
            (
                json!({"keybinds": [{"command": "no", "keys": []}]}),
                "no command",
            ),
            (json!({"surprise": 1}), "surprise"),
            (
                json!({"settings": [{"key": "n", "label": "N", "type": "number", "default": 5, "min": 0, "max": 1}]}),
                "default",
            ),
        ] {
            let error = parse(changes.clone()).unwrap_err();
            assert!(error.contains(expected), "{changes}: {error}");
        }
    }
}
