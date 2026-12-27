//! The complete set of backend operations the main window can call.
//! Each one also needs an entry in `build.rs` and a file in `capabilities/`.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use serde::Serialize;
use serde_json::Value;
use tauri::{
    AppHandle, State,
    ipc::{Channel, InvokeResponseBody},
};

use crate::{
    addons::{Addon, Addons, Event as AddonEvent, Fetched, Installed, Permission, Source},
    core::{
        clipboard::Clipboard,
        config::{ConfigFile, ConfigSnapshot, ConfigStore, Keybinds, Layout, Workspaces},
        paths::Paths,
        shortcuts::{Shortcut, Shortcuts},
        themes::{self, Imported, Theme},
    },
    terminal::{Event, Opened, Size, Terminals},
    updates::{self, Updates},
};

#[derive(Serialize)]
pub struct Startup {
    version: String,
    paths: Paths,
    config: ConfigSnapshot,
    themes: Vec<Theme>,
    addons: Vec<Addon>,
    /// Where the official addons come from. Empty for nowhere yet.
    official_address: String,
    /// Whether MOTH knows where to look for new versions of itself.
    can_update: bool,
    /// Windows' build number. The terminal display adapts to its console.
    windows_build: Option<u32>,
}

#[tauri::command(async)]
pub fn config_load(
    app: AppHandle,
    store: State<Arc<ConfigStore>>,
    addons: State<Addons>,
    paths: State<Paths>,
    updates: State<Updates>,
) -> Startup {
    let mut config = store.load();
    let themes = themes::load_all(&paths.themes);
    config.problems.extend(themes.problems);
    let official_address = addons.official_address().to_owned();
    let (addons, problems) = addons.load();
    config.problems.extend(problems);
    // Marks when the interface asked for its configuration, to diagnose slow starts.
    tracing::info!("configuration loaded");
    Startup {
        version: app.package_info().version.to_string(),
        paths: paths.inner().clone(),
        config,
        themes: themes.available,
        addons,
        official_address,
        can_update: updates.available(),
        windows_build: windows_build(),
    }
}

#[cfg(windows)]
fn windows_build() -> Option<u32> {
    Some(windows_version::OsVersion::current().build)
}

#[cfg(not(windows))]
fn windows_build() -> Option<u32> {
    None
}

/// Changes one value and returns the whole file as it now stands.
#[tauri::command(async)]
pub fn config_set(
    store: State<Arc<ConfigStore>>,
    file: ConfigFile,
    key: String,
    value: Value,
) -> Result<Value, String> {
    store.set(file, &key, value).map_err(|error| {
        tracing::warn!(%key, %error, "could not save configuration");
        error.to_string()
    })
}

/// Changes the shortcuts of the given actions in one write. `None` returns an
/// action to its defaults.
#[tauri::command(async)]
pub fn keybinds_set(
    store: State<Arc<ConfigStore>>,
    changes: BTreeMap<String, Option<Vec<String>>>,
) -> Result<Keybinds, String> {
    store.set_keybinds(changes).map_err(|error| {
        tracing::warn!(%error, "could not save keybinds");
        error.to_string()
    })
}

#[tauri::command(async)]
pub fn layout_reset(store: State<Arc<ConfigStore>>) -> Result<Layout, String> {
    store.reset_layout().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn workspace_save(
    store: State<Arc<ConfigStore>>,
    name: String,
    tabs: Vec<String>,
    active: usize,
) -> Result<Workspaces, String> {
    let saved = store.save_workspace(&name, tabs, active);
    saved.map_err(|e| e.to_string())
}

/// Restores the layout. The window restores the tabs.
#[tauri::command(async)]
pub fn workspace_open(store: State<Arc<ConfigStore>>, name: String) -> Result<Layout, String> {
    store.open_workspace(&name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn workspace_remove(
    store: State<Arc<ConfigStore>>,
    name: String,
) -> Result<Workspaces, String> {
    store.remove_workspace(&name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn profile_create(
    store: State<Arc<ConfigStore>>,
    name: String,
) -> Result<ConfigSnapshot, String> {
    store.create_profile(&name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn profile_switch(
    store: State<Arc<ConfigStore>>,
    name: String,
) -> Result<ConfigSnapshot, String> {
    store.switch_profile(&name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn profile_remove(store: State<Arc<ConfigStore>>, name: String) -> Result<Vec<String>, String> {
    store.remove_profile(&name).map_err(|e| e.to_string())
}

/// Returns the new theme's id.
#[tauri::command(async)]
pub fn theme_copy(paths: State<Paths>, id: String) -> Result<ThemeChange<String>, String> {
    let id = themes::copy(&paths.themes, &id)?;
    Ok(ThemeChange::new(&paths, id))
}

#[tauri::command(async)]
pub fn theme_save(
    paths: State<Paths>,
    id: String,
    theme: Value,
) -> Result<ThemeChange<()>, String> {
    themes::save(&paths.themes, &id, &theme)?;
    Ok(ThemeChange::new(&paths, ()))
}

#[tauri::command(async)]
pub fn theme_remove(paths: State<Paths>, id: String) -> Result<ThemeChange<()>, String> {
    themes::remove(&paths.themes, &id)?;
    Ok(ThemeChange::new(&paths, ()))
}

#[tauri::command(async)]
pub fn theme_import(
    paths: State<Paths>,
    from: String,
    replace: bool,
) -> Result<ThemeChange<Imported>, String> {
    let imported = themes::import(&paths.themes, &from, replace)?;
    Ok(ThemeChange::new(&paths, imported))
}

/// Returns the path of the new file.
#[tauri::command(async)]
pub fn theme_export(paths: State<Paths>, id: String) -> Result<PathBuf, String> {
    themes::export(&paths.themes, &id, &paths.exports)
}

/// What a change led to, and every theme there is now.
#[derive(Serialize)]
pub struct ThemeChange<T> {
    outcome: T,
    themes: Vec<Theme>,
}

impl<T> ThemeChange<T> {
    fn new(paths: &Paths, outcome: T) -> Self {
        let themes = themes::load_all(&paths.themes).available;
        Self { outcome, themes }
    }
}

/// Starts the shell from the user's settings. `output` receives raw bytes, then
/// the exit code as a number.
#[tauri::command(async)]
pub fn terminal_open(
    store: State<Arc<ConfigStore>>,
    terminals: State<Terminals>,
    cols: u16,
    rows: u16,
    output: Channel<InvokeResponseBody>,
) -> Result<Opened, String> {
    let emit = move |event| {
        let message = match event {
            Event::Output(bytes) => InvokeResponseBody::Raw(bytes),
            Event::Exit(code) => InvokeResponseBody::Json(code.to_string()),
        };
        output.send(message).is_ok()
    };
    terminals
        .open(&store.terminal(), Size { cols, rows }, emit)
        .map_err(|error| {
            tracing::warn!(%error, "could not open a terminal");
            error.to_string()
        })
}

#[tauri::command(async)]
pub fn terminal_write(terminals: State<Terminals>, id: u32, data: String) {
    terminals.write(id, data);
}

#[tauri::command(async)]
pub fn terminal_resize(terminals: State<Terminals>, id: u32, cols: u16, rows: u16) {
    terminals.resize(id, Size { cols, rows });
}

#[tauri::command(async)]
pub fn terminal_acknowledge(terminals: State<Terminals>, id: u32, bytes: usize) {
    terminals.acknowledge(id, bytes);
}

#[tauri::command(async)]
pub fn terminal_close(terminals: State<Terminals>, id: u32) {
    terminals.close(id);
}

#[tauri::command(async)]
pub fn clipboard_read(clipboard: State<Arc<Clipboard>>) -> Result<String, String> {
    clipboard.read().map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn clipboard_write(clipboard: State<Arc<Clipboard>>, text: String) -> Result<(), String> {
    clipboard.write(text).map_err(|error| error.to_string())
}

/// Sends what running addons cause to the window.
#[tauri::command(async)]
pub fn addons_listen(addons: State<Addons>, events: Channel<AddonEvent>) {
    addons.listen(move |event| {
        // Fails only while the page is going away.
        let _ = events.send(event);
    });
}

#[tauri::command(async)]
pub fn addon_install(
    addons: State<Addons>,
    from: String,
    replace: bool,
) -> Result<Installed, String> {
    addons.install(&from, replace)
}

/// Installs an addon from a directory.
#[tauri::command(async)]
pub fn addon_install_listed(
    addons: State<Addons>,
    source: Source,
    id: String,
    replace: bool,
) -> Result<Installed, String> {
    addons.install_listed(source, &id, replace)
}

/// A directory as it was last downloaded. Uses no network.
#[tauri::command(async)]
pub fn addon_directory(addons: State<Addons>, source: Source) -> Option<Fetched> {
    addons.directory(source)
}

#[tauri::command(async)]
pub fn addon_directory_refresh(addons: State<Addons>, source: Source) -> Result<Fetched, String> {
    addons.refresh_directory(source)
}

#[tauri::command(async)]
pub fn addon_remove(addons: State<Addons>, id: String) -> Result<Vec<Addon>, String> {
    addons.remove(&id)
}

#[tauri::command(async)]
pub fn addon_set_enabled(
    addons: State<Addons>,
    id: String,
    enabled: bool,
) -> Result<Vec<Addon>, String> {
    addons.set_enabled(&id, enabled)
}

#[tauri::command(async)]
pub fn addon_set_permission(
    addons: State<Addons>,
    id: String,
    permission: Permission,
    allowed: bool,
) -> Result<Vec<Addon>, String> {
    addons.set_permission(&id, permission, allowed)
}

#[tauri::command(async)]
pub fn addon_set_setting(
    addons: State<Addons>,
    id: String,
    key: String,
    value: Value,
) -> Result<Vec<Addon>, String> {
    addons.set_setting(&id, &key, value)
}

#[tauri::command(async)]
pub fn addon_run_command(addons: State<Addons>, id: String, command: String) -> Result<(), String> {
    addons.run_command(&id, &command)
}

#[tauri::command(async)]
pub fn addon_open_tab(addons: State<Addons>, id: String, tab: String) -> Result<(), String> {
    addons.open_tab(&id, &tab)
}

#[tauri::command(async)]
pub fn addon_close_tab(addons: State<Addons>, id: String, tab: String) {
    addons.close_tab(&id, &tab);
}

/// Something the user did in an addon's tab.
#[tauri::command(async)]
pub fn addon_act(
    addons: State<Addons>,
    id: String,
    tab: String,
    action: String,
    value: Value,
) -> Result<(), String> {
    addons.act(&id, &tab, action, value)
}

/// Makes these the only shortcuts that work in other programs. Returns what went
/// wrong with any of them.
#[tauri::command(async)]
pub fn addons_set_shortcuts(
    app: AppHandle,
    shortcuts: State<Shortcuts>,
    wanted: Vec<Shortcut>,
) -> Result<Vec<String>, String> {
    shortcuts.replace(&app, wanted)
}

/// The newer version of MOTH, if there is one.
#[tauri::command(async)]
pub fn update_check(
    store: State<Arc<ConfigStore>>,
    updates: State<Updates>,
) -> Result<Option<String>, String> {
    store.allow_download()?;
    Ok(updates.check()?.map(|version| version.to_string()))
}

/// Installs the version that the last check found.
#[tauri::command(async)]
pub fn update_install(
    app: AppHandle,
    store: State<Arc<ConfigStore>>,
    updates: State<Updates>,
) -> Result<updates::Installed, String> {
    store.allow_download()?;
    let done = updates.install()?;
    if matches!(done, updates::Installed::Closing) {
        app.exit(0);
    }
    Ok(done)
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
