//! User configuration, stored as TOML files people can edit by hand.
//!
//! Saving changes one value in the file as it is on disk, so comments, unknown
//! keys and edits made while MOTH is open all survive.

use std::{
    collections::BTreeMap,
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use toml_edit::{Array, DocumentMut, Item, Table, TableLike, value};

use super::{Problem, names};

const FONT_SIZE: Limits = Limits { min: 10, max: 24 };
const SIDEBAR_WIDTH: Limits = Limits { min: 160, max: 480 };
const SCROLLBACK: Limits = Limits {
    min: 0,
    max: 50_000,
};
const PANEL_SIZE: Limits = Limits { min: 120, max: 600 };

const MAX_TABS: usize = 50;
/// Holds a folder for every profile but the default one.
const PROFILES: &str = "profiles";

const PROFILE_TEMPLATE: &str = "# The profile MOTH uses. Empty is the default one.\n";
const WORKSPACES_TEMPLATE: &str =
    "# MOTH workspaces: tabs and panels to go back to.\n\n[workspaces]\n";
const ADDONS_TEMPLATE: &str =
    "# MOTH addons: which are on, what you allowed, and their settings.\n\n[addons]\n";
const SETTINGS_TEMPLATE: &str = "# MOTH settings. MOTH keeps your comments when it saves.\n\n[general]\n\n[interface]\n\n[terminal]\n\n[network]\n";
const LAYOUT_TEMPLATE: &str =
    "# MOTH layout.\n\n[sidebar]\n\n[panels.terminal]\n\n[panels.shortcuts]\n\n[status_bar]\n";
const KEYBINDS_TEMPLATE: &str = r#"# MOTH keybinds. Only list the actions you want to change.
# The Keybinds view changes this file for you, and shows each action's ID.
#
#   "layout.toggle_sidebar" = ["Ctrl+B", "F9"]   # several shortcuts
#   "list.next" = ["ArrowDown", "J"]             # Vim-style navigation
#   "app.quit" = []                              # no shortcut
#
# Run "Reload configuration" in MOTH to apply your edits.

[bindings]
"#;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Limits {
    min: u16,
    max: u16,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    general: General,
    interface: Interface,
    terminal: TerminalSettings,
    network: Network,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct General {
    start_view: String,
    /// Whether to show the terminal each time MOTH starts.
    open_terminal: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Interface {
    /// The theme's folder name.
    theme: String,
    /// Empty means the theme's font.
    font_family: String,
    font_size: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TerminalSettings {
    /// A program name or full path. Empty picks one.
    pub shell: String,
    pub shell_args: Vec<String>,
    /// Empty means the home folder.
    pub start_directory: String,
    /// Empty means the interface's font.
    pub font_family: String,
    pub font_size: u16,
    /// Lines kept above the screen.
    pub scrollback: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Network {
    /// Whether addons and updates may be downloaded when the user asks for it.
    pub downloads: bool,
    /// The git repository with the addon directory. Empty for none.
    pub directory: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Layout {
    sidebar: Sidebar,
    panels: Panels,
    status_bar: StatusBar,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Sidebar {
    visible: bool,
    width: u16,
    position: Side,
    /// IDs of views, for those that should come first.
    order: Vec<String>,
    hidden: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Panels {
    terminal: Panel,
    shortcuts: Panel,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Panel {
    visible: bool,
    /// Height at the bottom, width at either side.
    size: u16,
    position: Dock,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Dock {
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct StatusBar {
    visible: bool,
    position: Edge,
    workspace: bool,
    context: bool,
    hints: bool,
    terminal: bool,
    tab: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Edge {
    Top,
    Bottom,
}

/// Overrides only. The frontend owns the actions and their default keys, and
/// reports entries it does not recognise.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Keybinds {
    bindings: BTreeMap<String, Vec<String>>,
}

/// Which profile is in use.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct ActiveProfile {
    active: String,
}

pub type Workspaces = BTreeMap<String, Workspace>;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct SavedWorkspaces {
    workspaces: Workspaces,
}

/// Open tabs and the layout around them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Workspace {
    /// The view in each tab.
    tabs: Vec<String>,
    /// The position of the active one.
    active: usize,
    layout: Layout,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct AddonStates {
    addons: BTreeMap<String, AddonState>,
}

/// What the user decided about an addon. Unknown addons are off, with nothing allowed.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AddonState {
    pub enabled: bool,
    /// The address it was downloaded from. Empty if it was not.
    pub source: String,
    pub permissions: Vec<String>,
    pub settings: BTreeMap<String, Value>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            start_view: "home".into(),
            open_terminal: true,
        }
    }
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            theme: "default".into(),
            font_family: String::new(),
            font_size: 14,
        }
    }
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            shell: String::new(),
            shell_args: Vec::new(),
            start_directory: String::new(),
            font_family: String::new(),
            font_size: 14,
            scrollback: 5000,
        }
    }
}

impl Default for Network {
    fn default() -> Self {
        Self {
            downloads: true,
            directory: String::new(),
        }
    }
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            terminal: Panel {
                visible: true,
                size: 280,
                ..Panel::default()
            },
            shortcuts: Panel::default(),
        }
    }
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            visible: true,
            width: 220,
            position: Side::Left,
            order: Vec::new(),
            hidden: Vec::new(),
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            visible: false,
            size: 220,
            position: Dock::Bottom,
        }
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            visible: true,
            position: Edge::Bottom,
            workspace: true,
            context: true,
            hints: true,
            terminal: true,
            tab: true,
        }
    }
}

/// A configuration file's contents: how it starts out and what is valid.
trait Section: Default + DeserializeOwned + Serialize {
    const FILE: &'static str;
    const TEMPLATE: &'static str;
    /// Whether every profile uses the same file.
    const SHARED: bool = false;

    /// Brings out-of-range values back into range and describes each change.
    fn normalize(&mut self) -> Vec<String> {
        Vec::new()
    }
}

impl Section for Settings {
    const FILE: &'static str = "settings.toml";
    const TEMPLATE: &'static str = SETTINGS_TEMPLATE;

    fn normalize(&mut self) -> Vec<String> {
        let terminal = &mut self.terminal;
        [
            clamp(
                "interface.font_size",
                &mut self.interface.font_size,
                FONT_SIZE,
            ),
            clamp("terminal.font_size", &mut terminal.font_size, FONT_SIZE),
            clamp("terminal.scrollback", &mut terminal.scrollback, SCROLLBACK),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Section for Layout {
    const FILE: &'static str = "layout.toml";
    const TEMPLATE: &'static str = LAYOUT_TEMPLATE;

    fn normalize(&mut self) -> Vec<String> {
        let Panels {
            terminal,
            shortcuts,
        } = &mut self.panels;
        [
            clamp("sidebar.width", &mut self.sidebar.width, SIDEBAR_WIDTH),
            clamp("panels.terminal.size", &mut terminal.size, PANEL_SIZE),
            clamp("panels.shortcuts.size", &mut shortcuts.size, PANEL_SIZE),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Section for Keybinds {
    const FILE: &'static str = "keybinds.toml";
    const TEMPLATE: &'static str = KEYBINDS_TEMPLATE;
}

impl Section for AddonStates {
    const FILE: &'static str = "addons.toml";
    const TEMPLATE: &'static str = ADDONS_TEMPLATE;
    /// What an addon may do must not depend on which profile is in use.
    const SHARED: bool = true;
}

impl Section for ActiveProfile {
    const FILE: &'static str = "profile.toml";
    const TEMPLATE: &'static str = PROFILE_TEMPLATE;
    const SHARED: bool = true;
}

impl Section for SavedWorkspaces {
    const FILE: &'static str = "workspaces.toml";
    const TEMPLATE: &'static str = WORKSPACES_TEMPLATE;
}

fn clamp(key: &str, value: &mut u16, limits: Limits) -> Option<String> {
    let given = *value;
    *value = given.clamp(limits.min, limits.max);
    (*value != given).then(|| {
        format!(
            "{key} = {given} is outside {}-{}; using {value}",
            limits.min, limits.max
        )
    })
}

/// Files the frontend may change through `config_set`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFile {
    Settings,
    Layout,
}

#[derive(Debug, Serialize)]
pub struct ConfigSnapshot {
    settings: Settings,
    layout: Layout,
    keybinds: Keybinds,
    workspaces: Workspaces,
    /// Empty for the default one.
    profile: String,
    /// The others, in name order.
    profiles: Vec<String>,
    font_size_limits: Limits,
    sidebar_width_limits: Limits,
    panel_size_limits: Limits,
    scrollback_limits: Limits,
    pub problems: Vec<Problem>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not access {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("there is no setting called {0}")]
    UnknownKey(String),
    #[error("invalid value for {key}: {reason}")]
    InvalidValue { key: String, reason: String },
    #[error("could not write the configuration as TOML: {0}")]
    Serialize(String),
    #[error("{0}")]
    Refused(String),
}

pub struct ConfigStore {
    folder: PathBuf,
    /// The profile in use, once loaded. Held while a file is read and rewritten.
    active: Mutex<String>,
}

impl ConfigStore {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            active: Mutex::default(),
        }
    }

    /// Never fails: a file that cannot be used is reported and replaced by
    /// defaults in memory, and stays untouched on disk.
    pub fn load(&self) -> ConfigSnapshot {
        let mut active = self.lock();
        let mut problems = Vec::new();
        *active = self.load_section::<ActiveProfile>("", &mut problems).active;
        if !active.is_empty() && !self.profiles().contains(&active) {
            problems.push(Problem {
                file: ActiveProfile::FILE.into(),
                message: format!("There is no profile called {active:?}. Using the default one."),
            });
            active.clear();
        }
        self.snapshot(&active, problems)
    }

    fn lock(&self) -> MutexGuard<'_, String> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn snapshot(&self, active: &str, mut problems: Vec<Problem>) -> ConfigSnapshot {
        let saved: SavedWorkspaces = self.load_section(active, &mut problems);
        ConfigSnapshot {
            settings: self.load_section(active, &mut problems),
            layout: self.load_section(active, &mut problems),
            keybinds: self.load_section(active, &mut problems),
            workspaces: saved.workspaces,
            profile: active.into(),
            profiles: self.profiles(),
            font_size_limits: FONT_SIZE,
            sidebar_width_limits: SIDEBAR_WIDTH,
            panel_size_limits: PANEL_SIZE,
            scrollback_limits: SCROLLBACK,
            problems,
        }
    }

    /// The terminal settings as they are on disk now.
    pub fn terminal(&self) -> TerminalSettings {
        let active = self.lock();
        self.load_section::<Settings>(&active, &mut Vec::new())
            .terminal
    }

    /// Refuses unless the user allows downloads.
    pub fn allow_download(&self) -> Result<(), String> {
        if self.network().downloads {
            Ok(())
        } else {
            Err("downloads are turned off in Settings, under Network".into())
        }
    }

    /// What the user allows now.
    pub fn network(&self) -> Network {
        let active = self.lock();
        let settings: Settings = self.load_section(&active, &mut Vec::new());
        settings.network
    }

    pub fn addons(&self) -> (BTreeMap<String, AddonState>, Vec<Problem>) {
        let active = self.lock();
        let mut problems = Vec::new();
        let states: AddonStates = self.load_section(&active, &mut problems);
        (states.addons, problems)
    }

    /// Saves one addon's state. `None` leaves no trace of it.
    pub fn set_addon(&self, id: &str, state: Option<&AddonState>) -> Result<(), ConfigError> {
        let active = self.lock();
        let path = self.path::<AddonStates>(&active);
        let (mut states, mut base) = open_for_edit::<AddonStates>(&path)?;
        match state {
            Some(state) => {
                states.addons.insert(id.into(), state.clone());
            }
            None => {
                states.addons.remove(id);
                base = without(&base, "addons", id)?;
            }
        }
        write_merged(&path, &base, &states)
    }

    pub fn set(&self, file: ConfigFile, key: &str, value: Value) -> Result<Value, ConfigError> {
        let active = self.lock();
        match file {
            ConfigFile::Settings => self.set_in::<Settings>(&active, key, value),
            ConfigFile::Layout => self.set_in::<Layout>(&active, key, value),
        }
    }

    pub fn set_keybinds(
        &self,
        changes: BTreeMap<String, Option<Vec<String>>>,
    ) -> Result<Keybinds, ConfigError> {
        let active = self.lock();
        let path = self.path::<Keybinds>(&active);
        let (_, base) = open_for_edit::<Keybinds>(&path)?;
        let serialize = |error: &dyn std::fmt::Display| ConfigError::Serialize(error.to_string());
        let mut document: DocumentMut = base.parse().map_err(|e| serialize(&e))?;
        let bindings: &mut dyn TableLike = document
            .entry("bindings")
            .or_insert_with(toml_edit::table)
            .as_table_like_mut()
            .ok_or_else(|| serialize(&"bindings is not a table"))?;
        for (action, chords) in changes {
            match (chords, bindings.get_mut(&action)) {
                (None, _) => {
                    bindings.remove(&action);
                }
                (Some(chords), Some(Item::Value(old))) => {
                    replace_value(old, Array::from_iter(chords).into());
                }
                (Some(chords), _) => {
                    bindings.insert(&action, value(Array::from_iter(chords)));
                }
            }
        }
        let text = document.to_string();
        let updated = toml_edit::de::from_str(&text).map_err(|e| serialize(&e))?;
        write_atomic(&path, &text)?;
        Ok(updated)
    }

    /// Saves the current layout with these tabs, over a workspace of the same name.
    pub fn save_workspace(
        &self,
        name: &str,
        tabs: Vec<String>,
        at: usize,
    ) -> Result<Workspaces, ConfigError> {
        names::check(name).map_err(ConfigError::Refused)?;
        if tabs.is_empty() || tabs.len() > MAX_TABS || at >= tabs.len() {
            let limit = format!("a workspace can have 1 to {MAX_TABS} tabs");
            return Err(ConfigError::Refused(limit));
        }
        let active = self.lock();
        let workspace = Workspace {
            tabs,
            active: at,
            layout: self.load_section(&active, &mut Vec::new()),
        };
        let path = self.path::<SavedWorkspaces>(&active);
        let (mut saved, base) = open_for_edit::<SavedWorkspaces>(&path)?;
        saved.workspaces.insert(name.into(), workspace);
        write_merged(&path, &base, &saved)?;
        Ok(saved.workspaces)
    }

    pub fn remove_workspace(&self, name: &str) -> Result<Workspaces, ConfigError> {
        let active = self.lock();
        let path = self.path::<SavedWorkspaces>(&active);
        let (mut saved, base) = open_for_edit::<SavedWorkspaces>(&path)?;
        saved.workspaces.remove(name);
        write_merged(&path, &without(&base, "workspaces", name)?, &saved)?;
        Ok(saved.workspaces)
    }

    /// Makes a workspace's layout the current one.
    pub fn open_workspace(&self, name: &str) -> Result<Layout, ConfigError> {
        let active = self.lock();
        let mut saved: SavedWorkspaces = self.load_section(&active, &mut Vec::new());
        let workspace = saved.workspaces.remove(name).ok_or_else(|| {
            ConfigError::Refused(format!("there is no workspace called {name:?}"))
        })?;
        let mut layout = workspace.layout;
        layout.normalize();
        let path = self.path::<Layout>(&active);
        let (_, base) = open_for_edit::<Layout>(&path)?;
        write_merged(&path, &base, &layout)?;
        Ok(layout)
    }

    pub fn reset_layout(&self) -> Result<Layout, ConfigError> {
        let active = self.lock();
        let path = self.path::<Layout>(&active);
        let (_, base) = open_for_edit::<Layout>(&path)?;
        let layout = Layout::default();
        write_merged(&path, &base, &layout)?;
        Ok(layout)
    }

    /// Starts a profile as a copy of the current one, and switches to it.
    pub fn create_profile(&self, name: &str) -> Result<ConfigSnapshot, ConfigError> {
        names::check(name).map_err(ConfigError::Refused)?;
        let mut active = self.lock();
        let taken = self.profiles().into_iter().chain(["default".into()]);
        if taken
            .into_iter()
            .any(|other| other.to_lowercase() == name.to_lowercase())
        {
            let text = format!("there already is a profile called {name:?}");
            return Err(ConfigError::Refused(text));
        }
        for (from, to) in [
            (self.path::<Settings>(&active), self.path::<Settings>(name)),
            (self.path::<Layout>(&active), self.path::<Layout>(name)),
            (self.path::<Keybinds>(&active), self.path::<Keybinds>(name)),
            (
                self.path::<SavedWorkspaces>(&active),
                self.path::<SavedWorkspaces>(name),
            ),
        ] {
            if let Some(text) = read(&from)? {
                write_atomic(&to, &text)?;
            }
        }
        self.use_profile(&mut active, name)
    }

    /// An empty name is the default profile.
    pub fn switch_profile(&self, name: &str) -> Result<ConfigSnapshot, ConfigError> {
        let mut active = self.lock();
        if !name.is_empty() && !self.profiles().iter().any(|other| other == name) {
            let text = format!("there is no profile called {name:?}");
            return Err(ConfigError::Refused(text));
        }
        self.use_profile(&mut active, name)
    }

    /// Deletes a profile that is not in use, and returns the others.
    pub fn remove_profile(&self, name: &str) -> Result<Vec<String>, ConfigError> {
        let active = self.lock();
        if *active == name || !self.profiles().iter().any(|other| other == name) {
            let text = "the default profile and the one in use cannot be deleted";
            return Err(ConfigError::Refused(text.into()));
        }
        let path = self.folder.join(PROFILES).join(name);
        fs::remove_dir_all(&path).map_err(|source| ConfigError::Io { path, source })?;
        Ok(self.profiles())
    }

    fn use_profile(&self, active: &mut String, name: &str) -> Result<ConfigSnapshot, ConfigError> {
        let path = self.path::<ActiveProfile>("");
        let (_, base) = open_for_edit::<ActiveProfile>(&path)?;
        let chosen = ActiveProfile {
            active: name.into(),
        };
        write_merged(&path, &base, &chosen)?;
        *active = name.into();
        Ok(self.snapshot(active, Vec::new()))
    }

    /// Every profile but the default one.
    fn profiles(&self) -> Vec<String> {
        // There is no such folder until the first one is made.
        let entries = fs::read_dir(self.folder.join(PROFILES));
        let mut names: Vec<String> = entries
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| names::check(name).is_ok())
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    fn path<S: Section>(&self, active: &str) -> PathBuf {
        if S::SHARED || active.is_empty() {
            self.folder.join(S::FILE)
        } else {
            self.folder.join(PROFILES).join(active).join(S::FILE)
        }
    }

    fn load_section<S: Section>(&self, active: &str, problems: &mut Vec<Problem>) -> S {
        let path = self.path::<S>(active);
        let mut report = |message: String| {
            tracing::warn!(file = S::FILE, %message, "configuration problem");
            problems.push(Problem {
                file: S::FILE.into(),
                message,
            });
        };
        let mut section = match read(&path) {
            Ok(Some(text)) => toml_edit::de::from_str(&text).unwrap_or_else(|error| {
                report(format!("{error}. Using defaults for this file."));
                S::default()
            }),
            Ok(None) => {
                let section = S::default();
                if let Err(error) = write_merged(&path, S::TEMPLATE, &section) {
                    report(error.to_string());
                }
                section
            }
            Err(error) => {
                report(format!("{error}. Using defaults for this file."));
                S::default()
            }
        };
        section.normalize().into_iter().for_each(report);
        section
    }

    fn set_in<S: Section>(
        &self,
        active: &str,
        key: &str,
        value: Value,
    ) -> Result<Value, ConfigError> {
        let path = self.path::<S>(active);
        let (current, base) = open_for_edit::<S>(&path)?;

        let invalid = |error: serde_json::Error| ConfigError::InvalidValue {
            key: key.into(),
            reason: error.to_string(),
        };
        let mut json = serde_json::to_value(current).map_err(invalid)?;
        let slot = json
            .pointer_mut(&format!("/{}", key.replace('.', "/")))
            .filter(|slot| !slot.is_object())
            .ok_or_else(|| ConfigError::UnknownKey(key.into()))?;
        *slot = value;
        let mut updated: S = serde_json::from_value(json).map_err(invalid)?;
        updated.normalize();

        write_merged(&path, &base, &updated)?;
        serde_json::to_value(updated).map_err(invalid)
    }
}

/// Reads a file that is about to be changed. One that cannot be used is copied
/// aside first, because it may hold work worth recovering.
fn open_for_edit<S: Section>(path: &Path) -> Result<(S, String), ConfigError> {
    let text = read(path)?.unwrap_or_else(|| S::TEMPLATE.into());
    match toml_edit::de::from_str(&text) {
        Ok(section) => Ok((section, text)),
        Err(_) => {
            write_atomic(&path.with_extension("toml.invalid"), &text)?;
            Ok((S::default(), S::TEMPLATE.into()))
        }
    }
}

fn read(path: &Path) -> Result<Option<String>, ConfigError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::Io {
            path: path.into(),
            source,
        }),
    }
}

/// Writes `section` over `base`, keeping whatever else `base` contains.
fn write_merged<S: Section>(path: &Path, base: &str, section: &S) -> Result<(), ConfigError> {
    let serialize = |error: &dyn std::fmt::Display| ConfigError::Serialize(error.to_string());
    let mut document: DocumentMut = base.parse().map_err(|e| serialize(&e))?;
    let values: DocumentMut = toml_edit::ser::to_string_pretty(section)
        .map_err(|e| serialize(&e))?
        .parse()
        .map_err(|e| serialize(&e))?;
    merge(document.as_table_mut(), values.as_table());
    write_atomic(path, &document.to_string())
}

/// The file without one entry of a table. Merging only ever adds.
fn without(base: &str, table: &str, key: &str) -> Result<String, ConfigError> {
    let mut document: DocumentMut = base
        .parse()
        .map_err(|e: toml_edit::TomlError| ConfigError::Serialize(e.to_string()))?;
    if let Some(table) = document.get_mut(table).and_then(Item::as_table_like_mut) {
        table.remove(key);
    }
    Ok(document.to_string())
}

fn merge(target: &mut Table, source: &Table) {
    for (key, new) in source {
        match (target.get_mut(key), new) {
            (Some(Item::Table(old)), Item::Table(new)) => merge(old, new),
            (Some(Item::Value(old)), Item::Value(new)) => {
                replace_value(old, new.clone());
            }
            _ => {
                target.insert(key, new.clone());
            }
        }
    }
}

/// Keeps the spacing and comments around the old value.
fn replace_value(old: &mut toml_edit::Value, new: toml_edit::Value) {
    let decor = old.decor().clone();
    *old = new;
    *old.decor_mut() = decor;
}

/// A crash part-way through leaves the old file intact.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), ConfigError> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let write = || -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        // Windows refuses while another program, such as a virus scanner, has the
        // file open. That is over in a moment.
        for wait in [10, 20, 50, 100, 200] {
            match file.persist(path) {
                Err(e) if e.error.kind() == io::ErrorKind::PermissionDenied => file = e.file,
                done => return done.map(drop).map_err(Into::into),
            }
            thread::sleep(Duration::from_millis(wait));
        }
        file.persist(path)?;
        Ok(())
    };
    write().map_err(|source| ConfigError::Io {
        path: path.into(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn store() -> (tempfile::TempDir, ConfigStore) {
        let folder = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(folder.path().join("config"));
        (folder, store)
    }

    fn put(store: &ConfigStore, file: &str, text: &str) {
        fs::create_dir_all(&store.folder).unwrap();
        fs::write(store.folder.join(file), text).unwrap();
    }

    fn text(store: &ConfigStore, file: &str) -> String {
        fs::read_to_string(store.folder.join(file)).unwrap()
    }

    #[test]
    fn first_load_creates_readable_files() {
        let (_folder, store) = store();
        let first = store.load();
        assert!(first.problems.is_empty(), "{:?}", first.problems);
        assert_eq!(first.settings, Settings::default());
        for file in ["settings.toml", "layout.toml", "keybinds.toml"] {
            assert!(text(&store, file).starts_with("# MOTH"), "{file}");
        }

        let second = store.load();
        assert!(second.problems.is_empty(), "{:?}", second.problems);
        assert_eq!(second.layout, first.layout);
    }

    #[test]
    fn saved_values_survive_a_restart() {
        let (_folder, store) = store();
        store.load();
        store
            .set(ConfigFile::Layout, "sidebar.visible", json!(false))
            .unwrap();
        store
            .set(ConfigFile::Settings, "interface.font_size", json!(18))
            .unwrap();

        let reopened = ConfigStore::new(store.folder.clone()).load();
        assert!(!reopened.layout.sidebar.visible);
        assert_eq!(reopened.settings.interface.font_size, 18);
    }

    #[test]
    fn saving_keeps_comments_unknown_keys_and_outside_edits() {
        let (_folder, store) = store();
        store.load();
        put(
            &store,
            "settings.toml",
            "# mine\n[interface]\nfont_size = 12 # small\nfuture = true\n\n[general]\nstart_view = \"about\"\n",
        );
        store
            .set(ConfigFile::Settings, "interface.font_size", json!(16))
            .unwrap();

        let saved = text(&store, "settings.toml");
        for expected in [
            "# mine",
            "font_size = 16 # small",
            "future = true",
            "start_view = \"about\"",
        ] {
            assert!(
                saved.contains(expected),
                "missing {expected:?} in:\n{saved}"
            );
        }
    }

    #[test]
    fn broken_file_is_reported_and_left_alone() {
        let (_folder, store) = store();
        put(&store, "settings.toml", "not = = toml");
        let loaded = store.load();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.problems.len(), 1);
        assert_eq!(text(&store, "settings.toml"), "not = = toml");
    }

    #[test]
    fn saving_over_a_broken_file_backs_it_up() {
        let (_folder, store) = store();
        put(&store, "layout.toml", "[sidebar]\nwidth = \"wide\"\n");
        store
            .set(ConfigFile::Layout, "sidebar.width", json!(300))
            .unwrap();
        assert!(text(&store, "layout.toml.invalid").contains("wide"));
        assert_eq!(store.load().layout.sidebar.width, 300);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let (_folder, store) = store();
        put(&store, "settings.toml", "[interface]\nfont_size = 900\n");
        let loaded = store.load();
        assert_eq!(loaded.settings.interface.font_size, FONT_SIZE.max);
        assert_eq!(loaded.problems.len(), 1);

        let saved = store
            .set(ConfigFile::Layout, "sidebar.width", json!(1))
            .unwrap();
        assert_eq!(saved["sidebar"]["width"], SIDEBAR_WIDTH.min);
    }

    #[test]
    fn bad_keys_and_values_are_refused_without_writing() {
        let (_folder, store) = store();
        store.load();
        let before = text(&store, "settings.toml");
        for (key, value) in [
            ("interface.nope", json!(1)),
            ("interface", json!({})),
            ("", json!(1)),
            ("interface.font_size", json!("big")),
            ("interface.font_size", json!(-1)),
        ] {
            assert!(
                store.set(ConfigFile::Settings, key, value).is_err(),
                "{key}"
            );
        }
        assert_eq!(text(&store, "settings.toml"), before);
    }

    #[test]
    fn files_from_phase_1_upgrade_in_place() {
        let (_folder, store) = store();
        put(
            &store,
            "layout.toml",
            "# MOTH layout.\n\n[sidebar]\nvisible = true\nwidth = 300 # wide\n\n[status_bar]\nvisible = false\n",
        );
        let loaded = store.load();
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        assert_eq!(loaded.layout.sidebar.width, 300);
        assert!(!loaded.layout.status_bar.visible && loaded.layout.status_bar.hints);

        store
            .set(
                ConfigFile::Layout,
                "panels.shortcuts.position",
                json!("right"),
            )
            .unwrap();
        let saved = text(&store, "layout.toml");
        assert!(saved.starts_with("# MOTH layout.\n\n[sidebar]"), "{saved}");
        assert!(saved.contains("width = 300 # wide"), "{saved}");
        let again = store.load();
        assert!(again.problems.is_empty(), "{:?}\n{saved}", again.problems);
        assert_eq!(again.layout.panels.shortcuts.position, Dock::Right);
        assert!(!again.layout.status_bar.visible);
    }

    #[test]
    fn terminal_settings_from_older_files_use_defaults() {
        let (_folder, store) = store();
        put(&store, "settings.toml", "[interface]\nfont_size = 12\n");
        assert_eq!(store.terminal(), TerminalSettings::default());
        store
            .set(ConfigFile::Settings, "terminal.shell", json!("cmd"))
            .unwrap();
        store
            .set(ConfigFile::Settings, "terminal.shell_args", json!(["/k"]))
            .unwrap();
        let saved = store.terminal();
        assert_eq!(
            (saved.shell.as_str(), saved.shell_args),
            ("cmd", vec!["/k".into()])
        );
        assert_eq!(store.load().settings.interface.font_size, 12);
    }

    #[test]
    fn keybind_changes_keep_the_rest_of_the_file() {
        let (_folder, store) = store();
        put(
            &store,
            "keybinds.toml",
            "# mine\n[bindings]\n\"list.next\" = [\"J\"] # vim\n\"app.quit\" = []\n\"later.addon\" = [\"F9\"]\n",
        );
        let changes = BTreeMap::from([
            ("list.next".into(), Some(vec!["N".into(), "Ctrl+N".into()])),
            ("app.quit".into(), None),
            ("view.home".into(), Some(vec!["F2".into()])),
            ("never.set".into(), None),
        ]);
        let updated = store.set_keybinds(changes).unwrap();
        assert_eq!(updated, store.load().keybinds);
        assert_eq!(updated.bindings["list.next"], ["N", "Ctrl+N"]);
        assert_eq!(updated.bindings["view.home"], ["F2"]);
        assert!(!updated.bindings.contains_key("app.quit"));

        let saved = text(&store, "keybinds.toml");
        for expected in ["# mine", "# vim", "later.addon"] {
            assert!(
                saved.contains(expected),
                "missing {expected:?} in:\n{saved}"
            );
        }
    }

    #[test]
    fn keybinds_save_over_missing_and_broken_files() {
        let (_folder, store) = store();
        let change = || BTreeMap::from([("app.quit".to_string(), Some(vec!["F10".to_string()]))]);
        store.set_keybinds(change()).unwrap();
        assert!(text(&store, "keybinds.toml").starts_with("# MOTH keybinds"));

        put(&store, "keybinds.toml", "bindings = 3");
        store.set_keybinds(change()).unwrap();
        assert_eq!(text(&store, "keybinds.toml.invalid"), "bindings = 3");
        assert_eq!(store.load().keybinds.bindings["app.quit"], ["F10"]);
    }

    #[test]
    fn keybind_overrides_load() {
        let (_folder, store) = store();
        put(
            &store,
            "keybinds.toml",
            "[bindings]\n\"app.quit\" = []\n\"list.next\" = [\"J\"]\n",
        );
        let bindings = store.load().keybinds.bindings;
        assert_eq!(bindings["app.quit"], Vec::<String>::new());
        assert_eq!(bindings["list.next"], ["J"]);
    }

    #[test]
    fn waits_for_another_program_to_let_go_of_a_file() {
        let (_folder, store) = store();
        store.load();
        let open = fs::File::open(store.folder.join("layout.toml")).unwrap();
        let reader = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            drop(open);
        });
        let saved = store.set(ConfigFile::Layout, "sidebar.visible", json!(false));
        reader.join().unwrap();
        saved.unwrap();
    }

    #[test]
    fn workspaces_bring_their_layout_back() {
        let (_folder, store) = store();
        store.load();
        let set = |value: bool| {
            let value = json!(value);
            store
                .set(ConfigFile::Layout, "sidebar.visible", value)
                .unwrap();
        };
        set(false);
        let tabs = vec!["home".to_owned(), "about".to_owned()];
        store.save_workspace("Work 1", tabs.clone(), 1).unwrap();
        set(true);
        assert!(!store.open_workspace("Work 1").unwrap().sidebar.visible);
        let loaded = store.load();
        assert!(!loaded.layout.sidebar.visible);
        assert_eq!(loaded.workspaces["Work 1"].tabs, tabs);

        for bad in ["", "../up", "a/b", " a", "nul"] {
            assert!(store.save_workspace(bad, tabs.clone(), 0).is_err(), "{bad}");
        }
        assert!(store.reset_layout().unwrap().sidebar.visible);
        assert!(store.load().layout.sidebar.visible);
        assert!(store.save_workspace("x", tabs, 2).is_err());
        assert!(store.open_workspace("other").is_err());
        assert!(store.remove_workspace("Work 1").unwrap().is_empty());
        assert!(!text(&store, "workspaces.toml").contains("Work 1"));
    }

    #[test]
    fn profiles_have_their_own_settings_and_share_addons() {
        let (_folder, store) = store();
        store.load();
        let size = |value: u16| {
            let value = json!(value);
            store
                .set(ConfigFile::Settings, "interface.font_size", value)
                .unwrap();
        };
        size(18);
        // Starts as a copy.
        let made = store.create_profile("Night").unwrap();
        assert_eq!(
            (made.profile.as_str(), made.settings.interface.font_size),
            ("Night", 18)
        );
        size(12);
        let state = AddonState {
            enabled: true,
            ..AddonState::default()
        };
        store.set_addon("music", Some(&state)).unwrap();
        assert!(store.create_profile("night").is_err());
        assert!(store.create_profile("Default").is_err());
        assert!(store.remove_profile("Night").is_err());

        // Still in use after a restart.
        let store = ConfigStore::new(store.folder.clone());
        assert_eq!(store.load().settings.interface.font_size, 12);
        let back = store.switch_profile("").unwrap();
        assert_eq!(back.settings.interface.font_size, 18);
        assert!(store.addons().0["music"].enabled);
        for bad in ["", "..", "../config", "other"] {
            assert!(store.remove_profile(bad).is_err(), "{bad}");
        }
        assert!(store.remove_profile("Night").unwrap().is_empty());
        assert!(store.switch_profile("Night").is_err());
        assert_eq!(
            text(&store, "settings.toml")
                .matches("font_size = 18")
                .count(),
            1
        );
    }

    #[test]
    fn a_missing_profile_falls_back_to_the_default_one() {
        let (_folder, store) = store();
        put(&store, "profile.toml", "active = \"../..\"\n");
        let loaded = store.load();
        assert_eq!(loaded.profile, "");
        assert_eq!(loaded.problems.len(), 1);
    }
}
