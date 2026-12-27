mod addons;
mod commands;
mod core;
mod terminal;
mod updates;

use std::sync::Arc;

use tauri::{AppHandle, Manager, RunEvent, webview::PageLoadEvent};

use crate::{
    addons::{Addons, Official, Programs, Setup, host, runtime},
    core::{
        clipboard::Clipboard,
        config::ConfigStore,
        logging, mouse,
        paths::{self, Paths},
        programs,
        shortcuts::Shortcuts,
    },
    terminal::Terminals,
    updates::Updates,
};

pub use addons::tool::run as addon_tool;
pub use runtime::HOST_ARGUMENT;

/// Runs one addon, talking to the MOTH that started this process.
pub fn run_addon_host() {
    if host::run(std::io::stdin(), std::io::stdout()).is_err() {
        // The connection is gone, and with it anyone to tell.
        std::process::exit(1);
    }
}

fn show_window(app: AppHandle) -> impl Fn() {
    move || {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        if window.is_focused().unwrap_or(false) {
            return;
        }
        if let Err(error) = window.unminimize().and_then(|()| window.set_focus()) {
            tracing::warn!(%error, "could not bring the window to the front");
        }
    }
}

pub fn run() {
    terminal::allow_interrupts();
    tauri::Builder::default()
        .manage(Arc::<Clipboard>::default())
        .manage(Terminals::default())
        // A reloaded page has forgotten its terminals and addons, so nothing could close them.
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started {
                webview.state::<Terminals>().close_all();
                if let Some(addons) = webview.try_state::<Addons>() {
                    addons.stop_all();
                }
            }
        })
        .setup(|app| {
            let paths = Paths::resolve(app.path())?;
            // An unwritable log folder must not stop MOTH from starting.
            if let Err(error) = logging::init(&paths.logs) {
                eprintln!("MOTH could not start logging: {error}");
            }
            tracing::info!(version = %app.package_info().version, "MOTH started");
            let config = Arc::new(ConfigStore::new(paths.config.clone()));
            let official = Official::load(paths::home().as_deref());
            app.manage(Updates::new(
                official.updates.clone(),
                official.keys.clone(),
                app.package_info().version.clone(),
                paths.updates.clone(),
                paths.exports.clone(),
            ));
            let addons = Addons::new(Setup {
                folder: paths.addons.clone(),
                data: paths.addon_data.clone(),
                directory: paths.directory.clone(),
                official_directory: paths.official_directory.clone(),
                official,
                config: config.clone(),
                clipboard: app.state::<Arc<Clipboard>>().inner().clone(),
                moth: app.package_info().version.clone(),
                click: Box::new(mouse::click),
                programs: Programs {
                    list: programs::list,
                    open: programs::open,
                },
                show: Box::new(show_window(app.handle().clone())),
                connect: runtime::separate_process(),
            });
            let shortcuts = Shortcuts::default();
            let target = addons.clone();
            shortcuts.listen(move |shortcut| {
                // The system calls this on the main thread, which must not wait.
                let addons = target.clone();
                std::thread::spawn(move || {
                    addons.run_from_anywhere(&shortcut.addon, &shortcut.command);
                });
            });
            app.manage(shortcuts);
            app.manage(addons);
            app.manage(config);
            app.manage(paths);
            // Windows also looks for libraries in the current folder, and MOTH may
            // have been started in one it should not trust.
            std::env::set_current_dir(app.path().home_dir()?)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::config_load,
            commands::config_set,
            commands::keybinds_set,
            commands::layout_reset,
            commands::workspace_save,
            commands::workspace_open,
            commands::workspace_remove,
            commands::profile_create,
            commands::profile_switch,
            commands::profile_remove,
            commands::theme_copy,
            commands::theme_save,
            commands::theme_remove,
            commands::theme_import,
            commands::theme_export,
            commands::terminal_open,
            commands::terminal_write,
            commands::terminal_resize,
            commands::terminal_acknowledge,
            commands::terminal_close,
            commands::clipboard_read,
            commands::clipboard_write,
            commands::addons_listen,
            commands::addon_install,
            commands::addon_install_listed,
            commands::addon_directory,
            commands::addon_directory_refresh,
            commands::addon_remove,
            commands::addon_set_enabled,
            commands::addon_set_permission,
            commands::addon_set_setting,
            commands::addon_run_command,
            commands::addon_open_tab,
            commands::addon_close_tab,
            commands::addon_act,
            commands::addons_set_shortcuts,
            commands::update_check,
            commands::update_install,
            commands::quit
        ])
        .build(tauri::generate_context!())
        .expect("failed to start MOTH")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                app.state::<Terminals>().close_all();
                app.state::<Addons>().stop_all();
            }
        });
}
