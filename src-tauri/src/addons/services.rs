//! What addons can ask MOTH to do, and the permission each request needs.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{
    files,
    manifest::{Manifest, Permission},
    session::Session,
};
use crate::core::{
    clipboard::Clipboard,
    config::write_atomic,
    images::{self, Format},
    mouse::Button,
    programs::Program,
};

const MAX_STORAGE_BYTES: usize = 1024 * 1024;
const MAX_NOTICE_CHARS: usize = 300;

#[derive(Debug, Deserialize)]
#[serde(tag = "method", content = "args")]
pub enum Request {
    #[serde(rename = "tabs.open")]
    OpenTab { id: String },
    #[serde(rename = "settings.open")]
    OpenSetting { key: String },
    #[serde(rename = "timers.start")]
    StartTimer { id: u32, milliseconds: f64 },
    #[serde(rename = "timers.stop")]
    StopTimer { id: u32 },
    #[serde(rename = "files.list")]
    ListFiles {
        folder: String,
        endings: Vec<String>,
    },
    #[serde(rename = "audio.play")]
    Play { folder: String, path: String },
    #[serde(rename = "audio.pause")]
    Pause {},
    #[serde(rename = "audio.resume")]
    Resume {},
    #[serde(rename = "audio.stop")]
    Stop {},
    #[serde(rename = "audio.seek")]
    Seek { seconds: f64 },
    #[serde(rename = "audio.volume")]
    SetVolume { volume: f32 },
    #[serde(rename = "audio.status")]
    AudioStatus {},
    #[serde(rename = "images.convert")]
    ConvertImage {
        folder: String,
        path: String,
        /// The setting with the folder to save in. Next to the original without it.
        #[serde(default)]
        to: Option<String>,
        format: Format,
        quality: u8,
    },
    #[serde(rename = "mouse.click")]
    Click {
        button: Button,
        #[serde(default)]
        double: bool,
    },
    #[serde(rename = "programs.list")]
    ListPrograms {},
    #[serde(rename = "programs.open")]
    OpenProgram { id: String },
    #[serde(rename = "notifications.show")]
    Notify { text: String },
    #[serde(rename = "clipboard.read")]
    ReadClipboard {},
    #[serde(rename = "clipboard.write")]
    WriteClipboard { text: String },
    #[serde(rename = "storage.get")]
    GetStored { key: String },
    #[serde(rename = "storage.set")]
    Store {
        key: String,
        #[serde(default)]
        value: Value,
    },
    #[serde(rename = "storage.remove")]
    RemoveStored { key: String },
}

/// The part of a request that only the window can carry out.
#[derive(Debug, PartialEq)]
pub enum Effect {
    OpenTab(String),
    OpenSetting(String),
    Notify(String),
}

#[derive(Serialize)]
struct Converted {
    /// Of the new file.
    name: String,
    /// The sizes of the original and the new file, in bytes.
    before: Option<u64>,
    after: Option<u64>,
}

impl Request {
    /// `None` means the request cannot touch anything outside the addon.
    fn permission(&self) -> Option<Permission> {
        // No catch-all: a new request must state what it needs.
        match self {
            Self::Notify { .. } => Some(Permission::Notifications),
            Self::ReadClipboard {} => Some(Permission::ClipboardRead),
            Self::WriteClipboard { .. } => Some(Permission::ClipboardWrite),
            Self::ListFiles { .. } => Some(Permission::ListFiles),
            Self::Play { .. }
            | Self::Pause {}
            | Self::Resume {}
            | Self::Stop {}
            | Self::Seek { .. }
            | Self::SetVolume { .. }
            | Self::AudioStatus {} => Some(Permission::PlayAudio),
            Self::ConvertImage { .. } => Some(Permission::ConvertImages),
            Self::Click { .. } => Some(Permission::ClickMouse),
            Self::ListPrograms {} | Self::OpenProgram { .. } => Some(Permission::OpenPrograms),
            Self::OpenTab { .. }
            | Self::OpenSetting { .. }
            | Self::StartTimer { .. }
            | Self::StopTimer { .. }
            | Self::GetStored { .. }
            | Self::Store { .. }
            | Self::RemoveStored { .. } => None,
        }
    }
}

pub type Click = dyn Fn(Button, bool) -> Result<bool, String> + Send + Sync;

pub struct Programs {
    pub list: fn() -> Result<Vec<Program>, String>,
    pub open: fn(&str) -> Result<(), String>,
}

/// What an addon's requests work with.
pub struct Services<'a> {
    pub manifest: &'a Manifest,
    /// Must be current, so that taking a permission away works at once.
    pub granted: &'a [Permission],
    pub settings: &'a Map<String, Value>,
    pub storage: &'a Path,
    pub clipboard: &'a Clipboard,
    pub click: &'a Click,
    pub programs: &'a Programs,
    pub session: &'a Session,
    /// Whether the user has just pressed something in the addon.
    pub by_user: bool,
}

impl Services<'_> {
    /// The folder the user chose in one of the addon's settings.
    fn folder(&self, key: &str) -> Result<PathBuf, String> {
        let mut settings = self.manifest.settings.iter();
        if !settings.any(|setting| setting.key == key && setting.is_folder()) {
            return Err(format!("addon.json has no folder setting called {key:?}"));
        }
        match self.settings.get(key).and_then(Value::as_str) {
            Some(path) if !path.is_empty() => Ok(path.into()),
            _ => Err("no folder has been chosen in Settings".into()),
        }
    }

    /// Addons that act by themselves must not open anything.
    fn needs_user(&self) -> Result<(), String> {
        if self.by_user {
            Ok(())
        } else {
            Err("this only works right after the user has pressed something".into())
        }
    }

    fn show(&self, effect: Effect) -> Result<(Value, Option<Effect>), String> {
        self.needs_user()?;
        Ok((Value::Null, Some(effect)))
    }
}

/// Carries out a request, if the user allowed it.
pub fn perform(request: Value, services: &Services) -> Result<(Value, Option<Effect>), String> {
    let Services {
        granted,
        storage,
        clipboard,
        session,
        ..
    } = *services;
    let request: Request =
        serde_json::from_value(request).map_err(|e| format!("invalid request: {e}"))?;
    if let Some(permission) = request.permission()
        && !granted.contains(&permission)
    {
        let name = serde_json::to_value(permission).unwrap_or_default();
        return Err(format!("the user has not allowed {name}"));
    }
    let text_error = |e: &dyn std::fmt::Display| e.to_string();
    match request {
        Request::OpenTab { id } if services.manifest.can_open_tab(&id) => {
            services.show(Effect::OpenTab(id))
        }
        Request::OpenTab { id } => Err(format!("addon.json does not list a tab called {id:?}")),
        Request::OpenSetting { key } if services.settings.contains_key(&key) => {
            services.show(Effect::OpenSetting(key))
        }
        Request::OpenSetting { key } => {
            Err(format!("addon.json does not list a setting called {key:?}"))
        }
        Request::StartTimer { id, milliseconds } => {
            session.start_timer(id, milliseconds)?;
            Ok((Value::Null, None))
        }
        Request::StopTimer { id } => {
            session.stop_timer(id);
            Ok((Value::Null, None))
        }
        Request::ListFiles { folder, endings } => {
            answer(files::list(&services.folder(&folder)?, &endings)?)
        }
        Request::Play { folder, path } => {
            let file = files::find(&services.folder(&folder)?, &path)?;
            answer(session.play(&file)?)
        }
        Request::Pause {} => {
            session.player().pause();
            Ok((Value::Null, None))
        }
        Request::Resume {} => {
            session.player().resume();
            Ok((Value::Null, None))
        }
        Request::Stop {} => {
            session.player().stop();
            Ok((Value::Null, None))
        }
        Request::Seek { seconds } => answer(session.player().seek(seconds)?),
        Request::SetVolume { volume } => {
            session.player().set_volume(volume);
            Ok((Value::Null, None))
        }
        Request::AudioStatus {} => answer(session.player().status()),
        Request::ConvertImage {
            folder,
            path,
            to,
            format,
            quality,
        } => {
            let source = files::find(&services.folder(&folder)?, &path)?;
            let target = match to {
                Some(key) => services.folder(&key)?,
                None => source.parent().map(Path::to_path_buf).unwrap_or_default(),
            };
            let saved = images::convert(&source, &target, format, quality)?;
            let size = |path: &Path| fs::metadata(path).map(|file| file.len()).ok();
            let name = saved.file_name().unwrap_or_default();
            answer(Converted {
                name: name.to_string_lossy().into(),
                before: size(&source),
                after: size(&saved),
            })
        }
        Request::Click { button, double } => answer((services.click)(button, double)?),
        Request::ListPrograms {} => answer((services.programs.list)()?),
        Request::OpenProgram { id } => {
            services.needs_user()?;
            answer((services.programs.open)(&id)?)
        }
        Request::Notify { text } => {
            let text = text.chars().take(MAX_NOTICE_CHARS).collect();
            Ok((Value::Null, Some(Effect::Notify(text))))
        }
        Request::ReadClipboard {} => {
            let text = clipboard.read().map_err(|e| text_error(&e))?;
            Ok((text.into(), None))
        }
        Request::WriteClipboard { text } => {
            clipboard.write(text).map_err(|e| text_error(&e))?;
            Ok((Value::Null, None))
        }
        Request::GetStored { key } => {
            let value = load(storage)?.remove(&key).unwrap_or_default();
            Ok((value, None))
        }
        Request::Store { key, value } => {
            let mut values = load(storage)?;
            values.insert(key, value);
            save(storage, &values)
        }
        Request::RemoveStored { key } => {
            let mut values = load(storage)?;
            values.remove(&key);
            save(storage, &values)
        }
    }
}

fn answer(value: impl serde::Serialize) -> Result<(Value, Option<Effect>), String> {
    let value = serde_json::to_value(value).map_err(|e| e.to_string())?;
    Ok((value, None))
}

fn load(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|e| format!("its stored data is damaged: {e}"))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error.to_string()),
    }
}

fn save(path: &Path, values: &Map<String, Value>) -> Result<(Value, Option<Effect>), String> {
    let text = serde_json::to_string_pretty(values).map_err(|e| e.to_string())?;
    if text.len() > MAX_STORAGE_BYTES {
        return Err("an addon can store at most 1 MB".into());
    }
    write_atomic(path, &text).map_err(|e| e.to_string())?;
    Ok((Value::Null, None))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::addons::runtime;

    /// Asks for one thing, as an addon with a folder setting called "music".
    fn ask(
        folder: &Path,
        granted: &[Permission],
        method: &str,
        args: Value,
    ) -> Result<(Value, Option<Effect>), String> {
        let manifest = json!({
            "id": "test", "name": "T", "version": "1.0.0", "author": "A", "description": "D",
            "api_version": "1", "entry": "main.js", "tabs": [{"id": "main", "title": "M"}],
            "settings": [
                {"key": "music", "label": "M", "type": "folder"},
                {"key": "text", "label": "T", "type": "text", "default": ""},
            ],
        });
        let manifest =
            Manifest::parse(&manifest.to_string(), &semver::Version::new(0, 1, 0)).unwrap();
        let settings = json!({"music": folder, "text": folder});
        let (inbox, _requests) = runtime::inbox();
        perform(
            json!({"method": method, "args": args}),
            &Services {
                manifest: &manifest,
                granted,
                settings: settings.as_object().unwrap(),
                storage: &folder.join("data/a.json"),
                clipboard: &Clipboard::default(),
                click: &|_, _| Ok(true),
                programs: &Programs {
                    list: || Ok(Vec::new()),
                    open: |_| Ok(()),
                },
                session: &Session::new(inbox),
                by_user: false,
            },
        )
    }

    #[test]
    fn nothing_works_without_its_own_permission() {
        use Permission::*;
        let temp = tempfile::tempdir().unwrap();
        let all = [
            Notifications,
            ClipboardRead,
            ClipboardWrite,
            ListFiles,
            PlayAudio,
            ConvertImages,
            ClickMouse,
            OpenPrograms,
            GlobalShortcuts,
        ];
        for (method, args, needed) in [
            ("clipboard.read", json!({}), ClipboardRead),
            ("clipboard.write", json!({"text": "x"}), ClipboardWrite),
            ("notifications.show", json!({"text": "x"}), Notifications),
            (
                "files.list",
                json!({"folder": "music", "endings": []}),
                ListFiles,
            ),
            (
                "audio.play",
                json!({"folder": "music", "path": "a"}),
                PlayAudio,
            ),
            ("audio.status", json!({}), PlayAudio),
            (
                "images.convert",
                json!({"folder": "music", "path": "a", "format": "png", "quality": 90}),
                ConvertImages,
            ),
            ("mouse.click", json!({"button": "left"}), ClickMouse),
            ("programs.list", json!({}), OpenPrograms),
            ("programs.open", json!({"id": "a"}), OpenPrograms),
        ] {
            let others: Vec<Permission> = all.into_iter().filter(|p| *p != needed).collect();
            let error = ask(temp.path(), &others, method, args).unwrap_err();
            assert!(error.contains("not allowed"), "{method}: {error}");
        }
        let shown = ask(
            temp.path(),
            &[Notifications],
            "notifications.show",
            json!({"text": "hi"}),
        );
        assert_eq!(shown.unwrap().1, Some(Effect::Notify("hi".into())));
        let clicked = ask(
            temp.path(),
            &[ClickMouse],
            "mouse.click",
            json!({"button": "left"}),
        );
        assert_eq!(clicked.unwrap().0, true);
        for method in ["config_set", "terminal_open", "shell.run"] {
            let error = ask(temp.path(), &all, method, json!({})).unwrap_err();
            assert!(error.contains("invalid"));
        }
    }

    #[test]
    fn files_are_only_reached_through_a_folder_setting() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("a.mp3"), "").unwrap();
        let list = |folder: &str| {
            let args = json!({"folder": folder, "endings": ["mp3"]});
            ask(temp.path(), &[Permission::ListFiles], "files.list", args).map(|(value, _)| value)
        };
        assert_eq!(list("music").unwrap()["files"], json!(["a.mp3"]));
        // Text settings are the addon's to fill in with a default.
        assert!(list("text").unwrap_err().contains("no folder setting"));
        assert!(list("C:/").unwrap_err().contains("no folder setting"));
    }

    #[test]
    fn images_are_only_read_from_and_saved_in_chosen_folders() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("chosen");
        fs::create_dir_all(folder.join("inside")).unwrap();
        for name in ["secret.png", "chosen/inside/a.png"] {
            let image = image::RgbImage::new(2, 2);
            image.save(temp.path().join(name)).unwrap();
        }
        let convert = |args: Value| {
            let allowed = [Permission::ConvertImages];
            ask(&folder, &allowed, "images.convert", args).map(|(value, _)| value)
        };
        let args = |path: &str, to: Value| json!({"folder": "music", "path": path, "to": to, "format": "jpg", "quality": 90});
        let saved = convert(args("inside/a.png", Value::Null)).unwrap();
        assert_eq!(saved["name"], "a.jpg");
        assert!(folder.join("inside/a.jpg").is_file());
        convert(args("inside/a.png", json!("music"))).unwrap();
        assert!(folder.join("a.jpg").is_file());

        assert!(convert(args("../secret.png", Value::Null)).is_err());
        for to in ["text", "..", "C:/"] {
            let error = convert(args("inside/a.png", json!(to))).unwrap_err();
            assert!(error.contains("no folder setting"), "{to}: {error}");
        }
        let mut other = args("inside/a.png", Value::Null);
        other["format"] = json!("../x");
        assert!(convert(other).unwrap_err().contains("invalid"));
    }

    #[test]
    fn an_addon_cannot_open_anything_by_itself() {
        let temp = tempfile::tempdir().unwrap();
        for (method, args) in [
            ("tabs.open", json!({"id": "main"})),
            ("settings.open", json!({"key": "music"})),
            ("programs.open", json!({"id": "a"})),
        ] {
            let allowed = [Permission::OpenPrograms];
            let error = ask(temp.path(), &allowed, method, args).unwrap_err();
            assert!(error.contains("right after the user"), "{method}: {error}");
        }
    }

    #[test]
    fn storage_keeps_values_up_to_its_limit() {
        let temp = tempfile::tempdir().unwrap();
        let ask =
            |method: &str, args: Value| ask(temp.path(), &[], method, args).map(|(value, _)| value);
        assert_eq!(ask("storage.get", json!({"key": "a"})), Ok(Value::Null));
        ask("storage.set", json!({"key": "a", "value": [1, 2]})).unwrap();
        assert_eq!(ask("storage.get", json!({"key": "a"})), Ok(json!([1, 2])));
        let big = "x".repeat(MAX_STORAGE_BYTES);
        assert!(ask("storage.set", json!({"key": "b", "value": big})).is_err());
        assert_eq!(ask("storage.get", json!({"key": "a"})), Ok(json!([1, 2])));
        ask("storage.remove", json!({"key": "a"})).unwrap();
        assert_eq!(ask("storage.get", json!({"key": "a"})), Ok(Value::Null));
    }
}
