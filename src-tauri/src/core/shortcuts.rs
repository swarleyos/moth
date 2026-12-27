//! Shortcuts that work while another program has the keyboard.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, mpsc},
};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{HotKey, Modifiers},
};
use serde::Deserialize;
use tauri::AppHandle;

/// Keys in MOTH's own spelling, and the addon command they run.
#[derive(Clone, Debug, Deserialize)]
pub struct Shortcut {
    keys: String,
    pub addon: String,
    pub command: String,
}

/// What each registered shortcut runs, by the system's number for it.
#[derive(Clone, Default)]
pub struct Shortcuts(Arc<Mutex<HashMap<u32, Shortcut>>>);

thread_local! {
    /// Registering only works on the main thread, so this lives there.
    static SYSTEM: RefCell<Option<System>> = const { RefCell::new(None) };
}

struct System {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
}

impl Shortcuts {
    pub fn listen(&self, run: impl Fn(Shortcut) + Send + Sync + 'static) {
        let actions = self.0.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let actions = actions.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(shortcut) = actions.get(&event.id).cloned() {
                    drop(actions);
                    run(shortcut);
                }
            }
        }));
    }

    /// Makes these the only ones. Returns what went wrong with any of them.
    pub fn replace(&self, app: &AppHandle, wanted: Vec<Shortcut>) -> Result<Vec<String>, String> {
        let (sender, result) = mpsc::channel();
        let actions = self.0.clone();
        app.run_on_main_thread(move || {
            let _ = sender.send(replace(&actions, wanted));
        })
        .map_err(|e| e.to_string())?;
        result.recv().map_err(|e| e.to_string())
    }
}

fn replace(actions: &Mutex<HashMap<u32, Shortcut>>, wanted: Vec<Shortcut>) -> Vec<String> {
    let mut actions = actions.lock().unwrap_or_else(PoisonError::into_inner);
    SYSTEM.with_borrow_mut(|slot| {
        if let Some(system) = slot {
            for hotkey in system.registered.drain(..) {
                if let Err(error) = system.manager.unregister(hotkey) {
                    tracing::warn!(%error, "could not give a shortcut back");
                }
            }
        }
        actions.clear();
        if wanted.is_empty() {
            return Vec::new();
        }
        let system = match slot {
            Some(system) => system,
            None => match GlobalHotKeyManager::new() {
                Ok(manager) => slot.insert(System {
                    manager,
                    registered: Vec::new(),
                }),
                Err(error) => {
                    return vec![format!(
                        "Shortcuts cannot work in other programs here: {error}"
                    )];
                }
            },
        };
        let mut problems = Vec::new();
        for shortcut in wanted {
            let keys = &shortcut.keys;
            let result = parse(keys).and_then(|hotkey| {
                let failed = |_| "another program is using it".to_owned();
                system.manager.register(hotkey).map_err(failed)?;
                Ok(hotkey)
            });
            match result {
                Ok(hotkey) => {
                    system.registered.push(hotkey);
                    actions.insert(hotkey.id(), shortcut);
                }
                Err(reason) => problems.push(format!("{keys} only works in MOTH: {reason}")),
            }
        }
        problems
    })
}

/// Refuses keys that people type with, because no other program would get them.
fn parse(keys: &str) -> Result<HotKey, String> {
    let hotkey: HotKey = keys
        .parse()
        .map_err(|_| "the system does not know this key".to_owned())?;
    let name = keys.rsplit('+').next().unwrap_or_default();
    let function_key = name.len() > 1 && name.starts_with('F');
    if function_key || hotkey.mods.intersects(!Modifiers::SHIFT) {
        Ok(hotkey)
    } else {
        Err("it needs Ctrl, Alt or Meta".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_for_typing_are_refused() {
        for good in [
            "Ctrl+F6",
            "F8",
            "Shift+F8",
            "Ctrl+Alt+Space",
            "Ctrl+Alt+ArrowLeft",
            "Meta+K",
            "Ctrl+1",
        ] {
            assert!(parse(good).is_ok(), "{good}");
        }
        for bad in [
            "A",
            "F",
            "Shift+A",
            "Space",
            "Enter",
            "ArrowDown",
            "Ctrl+?",
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
