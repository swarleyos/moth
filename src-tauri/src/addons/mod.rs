//! Addons: what is installed, what the user allowed, and what is running.
//!
//! Addon code never runs in this process or in a web page. See `docs/addons.md`.

mod directory;
mod files;
mod git;
pub mod host;
mod manifest;
mod package;
mod protocol;
pub mod runtime;
mod services;
mod session;
mod signing;
pub mod tool;

use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use semver::Version;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::core::{
    Problem,
    clipboard::Clipboard,
    config::{AddonState, ConfigStore},
};
pub use directory::{Fetched, Official, Source};
use manifest::Manifest;
pub use manifest::Permission;
use package::Package;
use protocol::{Block, ToAddon};
use runtime::{Connect, Instance, Listener};
pub use services::Programs;
use services::{Click, Effect, Services};
use session::Session;
use signing::Key;

/// An installed addon, as the window shows it.
#[derive(Clone, Debug, Serialize)]
pub struct Addon {
    #[serde(flatten)]
    manifest: Manifest,
    enabled: bool,
    granted: Vec<Permission>,
    /// The address it was downloaded from. Empty if it was not.
    source: String,
    /// The value of every setting in the manifest.
    values: Map<String, Value>,
    /// Why it cannot run although it is enabled.
    problem: Option<String>,
    signature: Signature,
}

/// What MOTH knows about who made an addon.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Signature {
    None,
    Valid {
        key: Key,
        /// Whether it is the MOTH project's own.
        official: bool,
    },
    /// It is signed, but its files are no longer the same.
    Broken,
}

/// Whether a package comes from whoever made the installed copy.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    /// Both are signed with the same key.
    Same,
    /// The installed copy is signed, and this one is not signed with that key.
    Other,
    /// The installed copy has no signature to compare with.
    Unknown,
}

/// Something a running addon caused.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    View {
        addon: String,
        tab: String,
        blocks: Vec<Block>,
        error: Option<String>,
    },
    OpenTab {
        addon: String,
        tab: String,
    },
    OpenSetting {
        addon: String,
        key: String,
    },
    Notice {
        addon: String,
        text: String,
    },
    Error {
        addon: String,
        text: String,
    },
    /// It has ended. The next command or tab starts it again.
    Failed {
        addon: String,
        reason: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Installed {
    Done {
        id: String,
        addons: Vec<Addon>,
    },
    /// Nothing has changed. Replacing needs the user's agreement.
    Exists {
        name: String,
        version: Version,
        installed: Option<Version>,
        author: Author,
    },
}

pub struct Setup {
    pub folder: PathBuf,
    /// Where addons' own data goes.
    pub data: PathBuf,
    /// Where the downloaded lists of addons are kept.
    pub directory: PathBuf,
    pub official_directory: PathBuf,
    pub official: Official,
    pub config: Arc<ConfigStore>,
    pub clipboard: Arc<Clipboard>,
    pub click: Box<Click>,
    pub programs: Programs,
    /// Brings MOTH's window to the front.
    pub show: Box<dyn Fn() + Send + Sync>,
    pub moth: Version,
    pub connect: Connect,
}

type Emit = Box<dyn Fn(Event) + Send>;

#[derive(Clone)]
pub struct Addons(Arc<Shared>);

struct Shared {
    setup: Setup,
    emit: Mutex<Option<Emit>>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    installed: Vec<Addon>,
    running: HashMap<String, Running>,
    starts: u64,
}

struct Running {
    /// Different for each start, to tell an old process from its successor.
    number: u64,
    instance: Instance,
    session: Arc<Session>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.session.end();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Addons {
    pub fn new(setup: Setup) -> Self {
        Self(Arc::new(Shared {
            setup,
            emit: Mutex::default(),
            inner: Mutex::default(),
        }))
    }

    pub fn listen(&self, emit: impl Fn(Event) + Send + 'static) {
        *lock(&self.0.emit) = Some(Box::new(emit));
    }

    /// Stops everything and reads all addons again, so edited files take effect.
    pub fn load(&self) -> (Vec<Addon>, Vec<Problem>) {
        let mut inner = lock(&self.0.inner);
        inner.running.clear();
        let (states, mut problems) = self.0.setup.config.addons();
        inner.installed = self.0.discover(&states, &mut problems);
        inner.settle();
        (inner.installed.clone(), problems)
    }

    pub fn stop_all(&self) {
        lock(&self.0.inner).running.clear();
    }

    /// The addon directory as it was last downloaded.
    pub fn directory(&self, source: Source) -> Option<Fetched> {
        let (file, address) = self.0.directory(source);
        directory::load(file, &address).map(|list| self.0.trusted(source, list))
    }

    pub fn refresh_directory(&self, source: Source) -> Result<Fetched, String> {
        self.0.downloads()?;
        let (file, address) = self.0.directory(source);
        if address.is_empty() {
            return Err("no directory has been chosen".into());
        }
        directory::download(file, &address).map(|list| self.0.trusted(source, list))
    }

    /// Where the project's addons come from. Empty for nowhere yet.
    pub fn official_address(&self) -> &str {
        &self.0.setup.official.address
    }

    /// Installs an addon from the directory, if it is really the one that is listed.
    pub fn install_listed(
        &self,
        source: Source,
        id: &str,
        replace: bool,
    ) -> Result<Installed, String> {
        self.0.downloads()?;
        let list = self
            .directory(source)
            .ok_or("get the list first")?
            .directory;
        let mut listings = list.addons.into_iter();
        let listing = listings
            .find(|listing| listing.id == id)
            .ok_or("the directory does not list it")?;
        let download = git::download(&listing.address)?;
        let package = package::read(&download.files, &self.0.setup.moth)?;
        let found = &package.manifest;
        if found.id != listing.id || package.key != Some(listing.key) {
            return Err(
                "it is not signed by the author in the directory, so it may be somebody else's"
                    .into(),
            );
        }
        if found.version < listing.version {
            return Err(format!(
                "its repository has version {}, which is older than {} in the directory",
                found.version, listing.version
            ));
        }
        self.install_package(&package, &listing.address, replace)
    }

    /// Installs a package. Unless it is an update by the same author, it is turned
    /// off and nothing is allowed. `from` is a path, or the address of a git repository.
    pub fn install(&self, from: &str, replace: bool) -> Result<Installed, String> {
        let from = from.trim();
        if !git::is_address(from) {
            return self.install_from(from, "", replace);
        }
        self.0.downloads()?;
        let download = git::download(from)?;
        self.install_from(&download.files.to_string_lossy(), from, replace)
    }

    fn install_from(&self, path: &str, source: &str, replace: bool) -> Result<Installed, String> {
        // Windows' "Copy as path" adds quotes.
        let path = Path::new(path.trim().trim_matches('"'));
        if !path.is_absolute() {
            return Err("give the full path of a package or folder".into());
        }
        let package = package::read(path, &self.0.setup.moth)?;
        self.install_package(&package, source, replace)
    }

    fn install_package(
        &self,
        package: &Package,
        source: &str,
        replace: bool,
    ) -> Result<Installed, String> {
        let setup = &self.0.setup;
        let manifest = package.manifest.clone();
        let id = manifest.id.clone();
        let mut inner = lock(&self.0.inner);
        let target = setup.folder.join(&id);
        // A copy that was changed after signing is no longer known to be the author's.
        let author = match package::signer(&target) {
            Ok(Some(key)) if package.key == Some(key) => Author::Same,
            Ok(Some(_)) => Author::Other,
            _ => Author::Unknown,
        };
        if !replace && target.exists() {
            return Ok(Installed::Exists {
                name: manifest.name.to_string(),
                version: manifest.version,
                installed: inner.find(&id).ok().map(|a| a.manifest.version.clone()),
                author,
            });
        }
        inner.running.remove(&id);
        let (states, _) = setup.config.addons();
        let mut state = states.get(&id).cloned().unwrap_or_default();
        state.source = source.into();
        // Permissions were for the author of the old copy, and anyone can reuse its
        // id. Taken away first, so a failure cannot leave new code with old permissions.
        if author != Author::Same {
            state.enabled = false;
            state.permissions.clear();
        }
        let addon = Addon::new(manifest, &state, self.0.signature(Ok(package.key)));
        // Without those it no longer asks for, so that they need approval if it does again.
        self.save(&id, Some(&addon.state()))?;
        package
            .install(&setup.folder)
            .map_err(|e| format!("could not install it: {e}"))?;
        tracing::info!(addon = %id, version = %addon.manifest.version, "addon installed");

        inner.installed.retain(|addon| addon.manifest.id != id);
        inner.installed.push(addon);
        inner.settle();
        Ok(Installed::Done {
            id,
            addons: inner.installed.clone(),
        })
    }

    /// Deletes an addon with its settings and data.
    pub fn remove(&self, id: &str) -> Result<Vec<Addon>, String> {
        let mut inner = lock(&self.0.inner);
        inner.find(id)?;
        inner.running.remove(id);
        self.save(id, None)?;
        let remove = || -> io::Result<()> {
            match fs::remove_file(self.0.storage(id)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            fs::remove_dir_all(self.0.setup.folder.join(id))
        };
        remove().map_err(|e| format!("could not delete all of its files: {e}"))?;
        tracing::info!(addon = %id, "addon removed");
        inner.installed.retain(|addon| addon.manifest.id != id);
        inner.settle();
        Ok(inner.installed.clone())
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<Vec<Addon>, String> {
        self.change(id, |addon| {
            addon.enabled = enabled;
            Ok(())
        })
    }

    pub fn set_permission(
        &self,
        id: &str,
        permission: Permission,
        allowed: bool,
    ) -> Result<Vec<Addon>, String> {
        let addons = self.change(id, |addon| {
            if !addon.manifest.permissions.contains(&permission) {
                return Err("the addon does not ask for this permission".into());
            }
            addon.granted.retain(|granted| *granted != permission);
            if allowed {
                addon.granted.push(permission);
            }
            Ok(())
        })?;
        // Sound goes on without further requests that could be refused.
        if permission == Permission::PlayAudio
            && !allowed
            && let Some(running) = lock(&self.0.inner).running.get(id)
        {
            running.session.player().stop();
        }
        Ok(addons)
    }

    pub fn set_setting(&self, id: &str, key: &str, value: Value) -> Result<Vec<Addon>, String> {
        let addons = self.change(id, |addon| {
            let settings = &addon.manifest.settings;
            let setting = settings.iter().find(|setting| setting.key == key);
            if !setting.is_some_and(|setting| setting.accepts(&value)) {
                return Err(format!("{value} is not allowed for {key}"));
            }
            addon.values.insert(key.into(), value);
            Ok(())
        })?;
        let inner = lock(&self.0.inner);
        if let Some(running) = inner.running.get(id) {
            let values = inner.find(id)?.values.clone();
            running.instance.send(ToAddon::Settings { values });
        }
        Ok(addons)
    }

    pub fn run_command(&self, id: &str, command: &str) -> Result<(), String> {
        if !self.0.runnable(id)?.manifest.has_command(command) {
            return Err(format!("{id} has no command {command}"));
        }
        self.start(id)?;
        self.send(id, ToAddon::Command { id: command.into() })
    }

    /// Runs a command for a shortcut pressed in another program.
    pub fn run_from_anywhere(&self, id: &str, command: &str) {
        let result = self.0.runnable(id).and_then(|addon| {
            let allowed = addon.granted.contains(&Permission::GlobalShortcuts);
            if allowed && addon.manifest.works_everywhere(command) {
                self.run_command(id, command)
            } else {
                Err("it may not use shortcuts in other programs".into())
            }
        });
        if let Err(text) = result {
            let addon = id.into();
            self.0.emit(Event::Error { addon, text });
        }
    }

    pub fn open_tab(&self, id: &str, tab: &str) -> Result<(), String> {
        if !self.0.runnable(id)?.manifest.has_tab(tab) {
            return Err(format!("{id} has no tab {tab}"));
        }
        self.start(id)?;
        self.send(id, ToAddon::OpenTab { id: tab.into() })
    }

    /// Does nothing if the addon is not running.
    pub fn close_tab(&self, id: &str, tab: &str) {
        let _ = self.send(id, ToAddon::CloseTab { id: tab.into() });
    }

    pub fn act(&self, id: &str, tab: &str, action: String, value: Value) -> Result<(), String> {
        let tab = tab.into();
        self.send(id, ToAddon::Action { tab, action, value })
    }

    fn send(&self, id: &str, request: ToAddon) -> Result<(), String> {
        let inner = lock(&self.0.inner);
        let running = inner.running.get(id).ok_or("the addon is not running")?;
        running.instance.send(request);
        Ok(())
    }

    /// Starts an addon unless it is running already.
    fn start(&self, id: &str) -> Result<(), String> {
        let addon = self.0.runnable(id)?;
        let mut inner = lock(&self.0.inner);
        if inner.running.contains_key(id) {
            return Ok(());
        }
        let Manifest {
            entry,
            tabs,
            commands,
            ..
        } = &addon.manifest;
        let file = self.0.setup.folder.join(id).join(entry);
        let code = fs::read_to_string(&file).map_err(|e| format!("could not read {entry}: {e}"))?;
        let start = ToAddon::Start {
            code,
            moth_version: self.0.setup.moth.to_string(),
            api_version: manifest::API_VERSION.into(),
            tabs: tabs.iter().map(|tab| tab.id.clone()).collect(),
            commands: commands.iter().map(|command| command.id.clone()).collect(),
            settings: addon.values,
        };
        inner.starts += 1;
        let number = inner.starts;
        let (inbox, requests) = runtime::inbox();
        let session = Arc::new(Session::new(inbox.clone()));
        let link = Link {
            shared: Arc::downgrade(&self.0),
            addon: id.into(),
            number,
            session: session.clone(),
        };
        tracing::info!(addon = %id, "addon started");
        let instance =
            Instance::start(self.0.setup.connect.clone(), start, (inbox, requests), link);
        let running = Running {
            number,
            instance,
            session,
        };
        inner.running.insert(id.into(), running);
        Ok(())
    }

    /// Changes an addon and saves it. If either fails, nothing has changed.
    fn change(
        &self,
        id: &str,
        change: impl FnOnce(&mut Addon) -> Result<(), String>,
    ) -> Result<Vec<Addon>, String> {
        let mut inner = lock(&self.0.inner);
        let mut addon = inner.find(id)?.clone();
        change(&mut addon)?;
        self.save(id, Some(&addon.state()))?;
        if let Some(slot) = inner.installed.iter_mut().find(|a| a.manifest.id == id) {
            *slot = addon;
        }
        inner.settle();
        Ok(inner.installed.clone())
    }

    fn save(&self, id: &str, state: Option<&AddonState>) -> Result<(), String> {
        let config = &self.0.setup.config;
        config.set_addon(id, state).map_err(|e| e.to_string())
    }
}

impl Inner {
    fn find(&self, id: &str) -> Result<&Addon, String> {
        let mut addons = self.installed.iter();
        addons
            .find(|addon| addon.manifest.id == id)
            .ok_or_else(|| format!("no addon called {id} is installed"))
    }

    /// After any change: sorts, checks dependencies, and stops what may no longer run.
    fn settle(&mut self) {
        self.installed
            .sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        let enabled: BTreeMap<String, Version> = self
            .installed
            .iter()
            .filter(|addon| addon.enabled)
            .map(|addon| (addon.manifest.id.clone(), addon.manifest.version.clone()))
            .collect();
        for addon in &mut self.installed {
            let missing = addon.manifest.dependencies.iter().find(|needed| {
                !enabled
                    .get(&needed.id)
                    .is_some_and(|version| needed.version.matches(version))
            });
            addon.problem = missing.map(|needed| {
                format!(
                    "it needs the addon {} (version {}) to be installed and on",
                    needed.id, needed.version
                )
            });
        }
        let Self {
            installed, running, ..
        } = self;
        running.retain(|id, _| {
            let mut addons = installed.iter();
            addons.any(|addon| addon.manifest.id == *id && addon.can_run())
        });
    }
}

impl Addon {
    fn new(manifest: Manifest, state: &AddonState, signature: Signature) -> Self {
        // Saved values may be from an older version, or edited by hand.
        let values = manifest.settings.iter().map(|setting| {
            let saved = state.settings.get(&setting.key);
            let value = saved.filter(|value| setting.accepts(value)).cloned();
            let value = value.unwrap_or_else(|| setting.default_value());
            (setting.key.clone(), value)
        });
        let asked = manifest.permissions.iter().copied();
        Self {
            enabled: state.enabled,
            source: state.source.clone(),
            granted: asked
                .filter(|permission| state.permissions.contains(&permission_name(*permission)))
                .collect(),
            values: values.collect(),
            problem: None,
            signature,
            manifest,
        }
    }

    fn can_run(&self) -> bool {
        self.enabled && self.problem.is_none()
    }

    fn state(&self) -> AddonState {
        AddonState {
            enabled: self.enabled,
            source: self.source.clone(),
            permissions: self.granted.iter().copied().map(permission_name).collect(),
            settings: self.values.clone().into_iter().collect(),
        }
    }
}

/// The name used in manifests and in addons.toml.
fn permission_name(permission: Permission) -> String {
    match serde_json::to_value(permission) {
        Ok(Value::String(name)) => name,
        _ => unreachable!("permissions are written as names"),
    }
}

impl Shared {
    /// Refuses unless the user allows downloads.
    fn downloads(&self) -> Result<(), String> {
        if self.setup.config.network().downloads {
            Ok(())
        } else {
            Err("downloads are turned off in Settings, under Network".into())
        }
    }

    /// Where a list is kept, and the address it comes from.
    fn directory(&self, source: Source) -> (&Path, String) {
        let setup = &self.setup;
        match source {
            Source::Official => (&setup.official_directory, setup.official.address.clone()),
            Source::Community => (&setup.directory, setup.config.network().directory),
        }
    }

    /// Being on the official list is not enough: the project must have signed it.
    fn trusted(&self, source: Source, list: Fetched) -> Fetched {
        match source {
            Source::Official => list.only_signed_with(&self.setup.official.keys),
            Source::Community => list,
        }
    }

    fn signature(&self, signer: Result<Option<Key>, String>) -> Signature {
        match signer {
            Ok(None) => Signature::None,
            Ok(Some(key)) => Signature::Valid {
                key,
                official: self.setup.official.keys.contains(&key),
            },
            Err(_) => Signature::Broken,
        }
    }

    fn discover(
        &self,
        states: &BTreeMap<String, AddonState>,
        problems: &mut Vec<Problem>,
    ) -> Vec<Addon> {
        let mut report = |file: String, message: String| {
            tracing::warn!(%file, %message, "addon problem");
            problems.push(Problem { file, message });
        };
        let folders = package::installed(&self.setup.folder).unwrap_or_else(|error| {
            report(
                "addons".into(),
                format!("could not read the folder: {error}"),
            );
            Vec::new()
        });
        let mut addons = Vec::new();
        for path in folders {
            let folder = path.file_name().unwrap_or_default().to_string_lossy();
            let manifest = fs::read_to_string(path.join(manifest::FILE))
                .map_err(|e| e.to_string())
                .and_then(|text| Manifest::parse(&text, &self.setup.moth))
                .and_then(|manifest| {
                    if manifest.id == folder {
                        Ok(manifest)
                    } else {
                        Err(format!("the folder must be called {}", manifest.id))
                    }
                });
            match manifest {
                Ok(manifest) => {
                    let state = states.get(&manifest.id).cloned().unwrap_or_default();
                    let signature = self.signature(package::signer(&path));
                    addons.push(Addon::new(manifest, &state, signature));
                }
                Err(message) => report(format!("addons/{folder}/{}", manifest::FILE), message),
            }
        }
        addons
    }

    fn runnable(&self, id: &str) -> Result<Addon, String> {
        let inner = lock(&self.inner);
        let addon = inner.find(id)?;
        match &addon.problem {
            _ if !addon.enabled => Err(format!("{} is turned off", addon.manifest.name)),
            Some(problem) => Err(format!("{} cannot run: {problem}", addon.manifest.name)),
            None => Ok(addon.clone()),
        }
    }

    fn storage(&self, id: &str) -> PathBuf {
        self.setup.data.join(format!("{id}.json"))
    }

    fn emit(&self, event: Event) {
        if let Some(emit) = &*lock(&self.emit) {
            emit(event);
        }
    }
}

/// Connects one started addon to the rest of MOTH.
struct Link {
    shared: Weak<Shared>,
    addon: String,
    number: u64,
    session: Arc<Session>,
}

impl Link {
    /// Nothing, once MOTH has stopped or replaced this process.
    fn current(&self) -> Option<Arc<Shared>> {
        let shared = self.shared.upgrade()?;
        let inner = lock(&shared.inner);
        let current = inner.running.get(&self.addon)?.number == self.number;
        drop(inner);
        current.then_some(shared)
    }

    fn emit(&self, event: impl FnOnce(String) -> Event) {
        if let Some(shared) = self.current() {
            shared.emit(event(self.addon.clone()));
        }
    }
}

impl Listener for Link {
    fn view(&self, tab: &str, content: Result<Vec<Block>, String>) {
        let (blocks, error) = match content {
            Ok(blocks) => (blocks, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        self.emit(|addon| Event::View {
            addon,
            tab: tab.into(),
            blocks,
            error,
        });
    }

    fn call(&self, request: Value, by_user: bool) -> Result<Value, String> {
        let shared = self.current().ok_or("the addon has been stopped")?;
        let addon = shared.runnable(&self.addon)?;
        let services = Services {
            manifest: &addon.manifest,
            granted: &addon.granted,
            settings: &addon.values,
            storage: &shared.storage(&self.addon),
            clipboard: &shared.setup.clipboard,
            click: &*shared.setup.click,
            programs: &shared.setup.programs,
            session: &self.session,
            by_user,
        };
        let (value, effect) = services::perform(request, &services)?;
        match effect {
            None => {}
            Some(Effect::OpenTab(tab)) => {
                self.emit(|addon| Event::OpenTab { addon, tab });
                // The user may have pressed a shortcut in another program.
                (shared.setup.show)();
            }
            Some(Effect::OpenSetting(key)) => {
                self.emit(|addon| Event::OpenSetting { addon, key });
            }
            Some(Effect::Notify(text)) => self.emit(|addon| Event::Notice { addon, text }),
        }
        Ok(value)
    }

    fn error(&self, text: &str) {
        tracing::warn!(addon = %self.addon, %text, "addon error");
        self.emit(|addon| Event::Error {
            addon,
            text: text.into(),
        });
    }

    fn log(&self, text: &str) {
        tracing::info!(addon = %self.addon, %text, "addon log");
    }

    fn failed(&self, reason: &str) {
        let Some(shared) = self.current() else {
            return;
        };
        tracing::warn!(addon = %self.addon, %reason, "addon failed");
        let ended = lock(&shared.inner).running.remove(&self.addon);
        drop(ended);
        shared.emit(Event::Failed {
            addon: self.addon.clone(),
            reason: reason.into(),
        });
    }
}

#[cfg(test)]
mod tests;
