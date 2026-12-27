//! Whole addons, from package to screen. The host runs in a thread instead of a
//! process here; `tests/smoke/addons.mjs` covers the real thing.

use std::{
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use serde_json::json;

use super::*;
use runtime::Connection;

struct World {
    folder: tempfile::TempDir,
    addons: Addons,
    events: Receiver<Event>,
}

fn in_a_thread() -> Connect {
    Arc::new(|| {
        let (from_moth, input) = io::pipe()?;
        let (output, to_moth) = io::pipe()?;
        std::thread::spawn(move || {
            // An error means MOTH closed the connection.
            let _ = host::run(from_moth, to_moth);
        });
        Ok(Connection {
            input: Box::new(input),
            output: Box::new(output),
            kill: Box::new(|| {}),
        })
    })
}

fn open(folder: tempfile::TempDir, keys: Vec<Key>) -> World {
    let path = folder.path();
    let addons = Addons::new(Setup {
        folder: path.join("addons"),
        data: path.join("data"),
        directory: path.join("directory.json"),
        official_directory: path.join("official-directory.json"),
        official: Official {
            address: "https://example.test/official".into(),
            keys,
            ..Official::default()
        },
        config: Arc::new(ConfigStore::new(path.join("config"))),
        clipboard: Arc::default(),
        click: Box::new(|_, _| Ok(true)),
        programs: Programs {
            list: || Ok(Vec::new()),
            open: |_| Ok(()),
        },
        show: Box::new(|| {}),
        moth: Version::new(0, 1, 0),
        connect: in_a_thread(),
    });
    let (sender, events) = channel();
    addons.listen(move |event| {
        let _ = sender.send(event);
    });
    addons.load();
    World {
        folder,
        addons,
        events,
    }
}

impl World {
    fn new() -> Self {
        open(tempfile::tempdir().unwrap(), Vec::new())
    }

    /// Writes an addon and returns its folder, ready to install.
    fn source(&self, id: &str, code: &str, changes: Value) -> String {
        let mut manifest = json!({
            "id": id, "name": id, "version": "1.0.0", "author": "A", "description": "D",
            "api_version": "1", "entry": "main.js",
            "tabs": [{"id": "main", "title": "Main"}],
            "commands": [{"id": "go", "title": "Go"}],
        });
        for (key, value) in changes.as_object().unwrap() {
            manifest[key] = value.clone();
        }
        let source = self.folder.path().join("source").join(id);
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("addon.json"), manifest.to_string()).unwrap();
        fs::write(source.join("main.js"), code).unwrap();
        source.to_string_lossy().into()
    }

    fn install(&self, id: &str, code: &str, changes: Value) {
        let path = self.source(id, code, changes);
        self.addons.install(&path, false).unwrap();
        self.addons.set_enabled(id, true).unwrap();
    }

    fn event(&self) -> Event {
        self.events.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn event_json(&self) -> Value {
        serde_json::to_value(self.event()).unwrap()
    }
}

fn find<'a>(addons: &'a [Addon], id: &str) -> &'a Addon {
    addons.iter().find(|a| a.manifest.id == id).unwrap()
}

const COUNTER: &str = r#"
    let count = moth.storage.get("count") ?? 0;
    const add = () => { count += moth.settings.get("step"); moth.storage.set("count", count); };
    moth.commands.on("go", add);
    moth.tabs.on("main", {
        render: () => [moth.ui.text(count), moth.ui.button("Add", "add")],
        actions: { add },
    });
"#;

fn step() -> Value {
    json!({"settings": [{"key": "step", "label": "S", "type": "number", "default": 1, "min": 1, "max": 9}]})
}

#[test]
fn an_addon_shows_a_tab_handles_actions_and_keeps_data() {
    let world = World::new();
    world.install("counter", COUNTER, step());
    let shown = |world: &World| world.event_json()["blocks"][0]["text"].clone();

    world.addons.open_tab("counter", "main").unwrap();
    assert_eq!(shown(&world), "0");
    world
        .addons
        .act("counter", "main", "add".into(), Value::Null)
        .unwrap();
    assert_eq!(shown(&world), "1");
    world
        .addons
        .set_setting("counter", "step", json!(5))
        .unwrap();
    world.addons.run_command("counter", "go").unwrap();
    assert_eq!(shown(&world), "6");

    // Settings, permission to run and data all survive a restart.
    let world = open(world.folder, Vec::new());
    world.addons.run_command("counter", "go").unwrap();
    world.addons.open_tab("counter", "main").unwrap();
    assert_eq!(shown(&world), "11");
}

#[test]
fn permissions_are_asked_for_granted_and_taken_away() {
    let world = World::new();
    let code = r#"moth.commands.on("go", () => moth.notifications.show("hi"));"#;
    world.install("a", code, json!({"permissions": ["notifications"]}));
    let go = || {
        world.addons.run_command("a", "go").unwrap();
        world.event_json()
    };
    assert!(go()["text"].as_str().unwrap().contains("not allowed"));

    let allow = |allowed| {
        let changed = world
            .addons
            .set_permission("a", Permission::Notifications, allowed);
        changed.unwrap();
    };
    allow(true);
    assert_eq!(go(), json!({"type": "notice", "addon": "a", "text": "hi"}));
    allow(false);
    assert_eq!(go()["type"], "error");

    let other = world
        .addons
        .set_permission("a", Permission::ClipboardRead, true);
    assert!(other.is_err());
}

#[test]
fn the_script_has_nothing_but_the_language_and_the_api() {
    let world = World::new();
    let code = r#"
        const names = ["fetch", "XMLHttpRequest", "WebSocket", "window", "document", "self", "process", "require",
          "Deno", "std", "os", "setTimeout", "Worker", "__TAURI_INTERNALS__", "native", "start"];
        moth.commands.on("go", async () => {
          const found = names.filter((name) => name in globalThis);
          const files = await import("std").then(() => "std", () => "none");
          const own = await import("./addon.json").then(() => "file", () => "none");
          let changed = "no";
          try { moth.storage.get = null; changed = "yes"; } catch {}
          throw new Error(`found=${found} files=${files} own=${own} changed=${changed}`);
        });
    "#;
    world.install("a", code, json!({}));
    world.addons.run_command("a", "go").unwrap();
    let text = world.event_json()["text"].clone();
    assert_eq!(text, "Error: found= files=none own=none changed=no");
}

#[test]
fn mistakes_are_reported_and_the_addon_goes_on() {
    let world = World::new();
    let code = r#"
        let broken = true;
        moth.commands.on("go", () => { broken = false; throw new Error("oops"); });
        moth.tabs.on("main", { render() { if (broken) nothing(); return [{ type: "html" }]; } });
    "#;
    world.install("a", code, json!({}));
    world.addons.open_tab("a", "main").unwrap();
    let error = world.event_json()["error"].clone();
    assert!(error.as_str().unwrap().contains("nothing is not defined"));
    world.addons.run_command("a", "go").unwrap();
    let error = world.event_json()["error"].clone();
    assert!(error.as_str().unwrap().contains("not valid"), "{error}");
    assert_eq!(world.event_json()["text"], "Error: oops");
}

#[test]
fn addons_that_cannot_go_on_are_ended_and_can_start_again() {
    let world = World::new();
    let failing = |id: &str, code: &str, expected: &str| {
        world.install(id, code, json!({}));
        for _ in 0..2 {
            world.addons.run_command(id, "go").unwrap();
            let event = world.event_json();
            assert_eq!(event["type"], "failed", "{id}: {event}");
            let reason = event["reason"].as_str().unwrap();
            assert!(reason.contains(expected), "{id}: {reason}");
        }
    };
    failing("syntax", "this is not javascript", "expect");
    failing("throws", "throw new Error('at start')", "at start");
    let chatty = r#"moth.commands.on("go", () => { for (;;) moth.storage.get("x"); });"#;
    failing("chatty", chatty, "requests at once");
}

#[test]
fn endless_scripts_run_out_of_time() {
    let world = World::new();
    let scripts = [
        (
            "loop",
            r#"moth.commands.on("go", () => { for (;;) try { for (;;); } catch {} });"#,
        ),
        (
            "jobs",
            r#"moth.commands.on("go", async () => { for (;;) await null; });"#,
        ),
        ("start", "for (;;);"),
    ];
    for (id, code) in scripts {
        world.install(id, code, json!({}));
        world.addons.run_command(id, "go").unwrap();
    }
    for _ in scripts {
        let event = world.event_json();
        assert!(
            event["reason"].as_str().unwrap().contains("longer than"),
            "{event}"
        );
    }
}

#[test]
fn greedy_scripts_hit_their_limits() {
    let world = World::new();
    let code = r#"moth.commands.on("go", () => { const all = []; for (;;) all.push(new Uint8Array(1e6)); });"#;
    world.install("memory", code, json!({}));
    world.addons.run_command("memory", "go").unwrap();
    assert!(world.event_json().to_string().contains("memory"));
    let code = r#"moth.commands.on("go", () => { const deep = () => deep() + 1; deep(); });"#;
    world.install("stack", code, json!({}));
    world.addons.run_command("stack", "go").unwrap();
    assert!(world.event_json().to_string().contains("call stack"));
}

#[test]
fn an_addon_that_is_off_cannot_run() {
    let world = World::new();
    let path = world.source("a", COUNTER, step());
    world.addons.install(&path, false).unwrap();
    assert!(world.addons.run_command("a", "go").is_err());
    world.addons.set_enabled("a", true).unwrap();
    world.addons.open_tab("a", "main").unwrap();
    world.event();
    world.addons.set_enabled("a", false).unwrap();
    assert!(world.addons.open_tab("a", "main").is_err());
    let act = world.addons.act("a", "main", "add".into(), Value::Null);
    assert!(act.is_err());
    assert!(world.addons.run_command("a", "no-such-command").is_err());
}

#[test]
fn replacing_takes_permissions_away_and_removing_leaves_nothing() {
    let world = World::new();
    let changes = json!({"permissions": ["clipboard.read"], "settings": step()["settings"]});
    world.install("a", COUNTER, changes.clone());
    world.addons.set_setting("a", "step", json!(3)).unwrap();
    world
        .addons
        .set_permission("a", Permission::ClipboardRead, true)
        .unwrap();
    world.addons.run_command("a", "go").unwrap();
    world.addons.open_tab("a", "main").unwrap();
    assert_eq!(world.event_json()["blocks"][0]["text"], "3");

    let path = world.source("a", COUNTER, changes);
    let again = world.addons.install(&path, false).unwrap();
    assert!(matches!(again, Installed::Exists { .. }));
    let Installed::Done { addons, .. } = world.addons.install(&path, true).unwrap() else {
        panic!()
    };
    let addon = find(&addons, "a");
    assert!(!addon.enabled && addon.granted.is_empty());
    assert_eq!(addon.values["step"], 3);

    assert!(world.addons.remove("a").unwrap().is_empty());
    let left = |name: &str| {
        fs::read_dir(world.folder.path().join(name))
            .unwrap()
            .count()
    };
    assert_eq!((left("addons"), left("data")), (0, 0));
    let config = fs::read_to_string(world.folder.path().join("config/addons.toml")).unwrap();
    assert!(!config.contains("addons.a"), "{config}");
}

#[test]
fn updates_by_the_same_author_keep_what_was_allowed() {
    let [mine, other] = [(); 2].map(|()| signing::Secret::new().unwrap());
    let world = open(tempfile::tempdir().unwrap(), vec![other.key()]);
    let asks = |list: Value| json!({"permissions": list, "settings": step()["settings"]});
    let both = json!(["clipboard.read", "notifications"]);
    let source = |changes: Value, secret: Option<&signing::Secret>| {
        let path = PathBuf::from(world.source("a", COUNTER, changes));
        let _ = fs::remove_file(path.join(signing::FILE));
        if let Some(secret) = secret {
            let package = package::open(&path, &Version::new(0, 1, 0)).unwrap();
            let text = secret.sign(package.files()).unwrap();
            fs::write(path.join(signing::FILE), text).unwrap();
        }
        path.to_string_lossy().into_owned()
    };
    let author = |path: &str| match world.addons.install(path, false).unwrap() {
        Installed::Exists { author, .. } => author,
        done => panic!("{done:?}"),
    };
    let replace = |path: &str| match world.addons.install(path, true).unwrap() {
        Installed::Done { addons, .. } => find(&addons, "a").clone(),
        exists => panic!("{exists:?}"),
    };
    world
        .addons
        .install(&source(asks(both.clone()), Some(&mine)), false)
        .unwrap();
    for permission in [Permission::ClipboardRead, Permission::Notifications] {
        world.addons.set_permission("a", permission, true).unwrap();
    }
    world.addons.set_enabled("a", true).unwrap();

    // Signed with the same key: what it still asks for stays allowed.
    let path = source(asks(json!(["notifications", "mouse.click"])), Some(&mine));
    assert_eq!(author(&path), Author::Same);
    let updated = replace(&path);
    assert!(updated.enabled);
    assert_eq!(updated.granted, [Permission::Notifications]);
    assert!(matches!(
        updated.signature,
        Signature::Valid {
            official: false,
            ..
        }
    ));
    // What it stopped asking for needs approval again.
    let path = source(asks(both.clone()), Some(&mine));
    assert_eq!(replace(&path).granted, [Permission::Notifications]);

    for secret in [None, Some(&other)] {
        let path = source(asks(both.clone()), secret);
        assert_eq!(author(&path), Author::Other);
    }
    let replaced = replace(&source(asks(both.clone()), Some(&other)));
    assert!(!replaced.enabled && replaced.granted.is_empty());
    // Its key is the project's in this test.
    assert!(matches!(
        replaced.signature,
        Signature::Valid { official: true, .. }
    ));

    // An installed copy that somebody changed is not the author's any more.
    world
        .addons
        .set_permission("a", Permission::Notifications, true)
        .unwrap();
    let installed = world.folder.path().join("addons/a/main.js");
    fs::write(installed, "changed").unwrap();
    assert_eq!(
        find(&world.addons.load().0, "a").signature,
        Signature::Broken
    );
    let path = source(asks(both), Some(&other));
    assert_eq!(author(&path), Author::Unknown);
    assert!(replace(&path).granted.is_empty());

    // Changed on the way here.
    fs::write(Path::new(&path).join("main.js"), "evil").unwrap();
    let error = world.addons.install(&path, true).unwrap_err();
    assert!(error.contains("not the ones that were signed"), "{error}");
}

#[test]
fn the_official_list_only_has_what_the_project_signed() {
    let [project, other] = [(); 2].map(|()| signing::Secret::new().unwrap().key());
    let world = open(tempfile::tempdir().unwrap(), vec![project]);
    let entry = |id: &str, key: Key| {
        json!({"id": id, "name": id, "author": "A", "description": "D", "version": "1.0.0",
            "permissions": [], "address": "https://example.test/official#a", "key": key})
    };
    let list =
        json!({"schema": 1, "name": "T", "addons": [entry("a", project), entry("b", other)]});
    let saved =
        json!({"address": "https://example.test/official", "fetched": 1, "text": list.to_string()});
    fs::write(
        world.folder.path().join("official-directory.json"),
        saved.to_string(),
    )
    .unwrap();
    let found = world.addons.directory(Source::Official).unwrap().directory;
    assert_eq!(found.addons.len(), 1);
    assert_eq!(found.addons[0].id, "a");
    assert_eq!(found.problems, ["b: not an official key"]);
    let install = world.addons.install_listed(Source::Official, "b", false);
    assert!(install.unwrap_err().contains("does not list it"));
    assert!(world.addons.directory(Source::Community).is_none());
}

#[test]
fn dependencies_must_be_installed_and_on() {
    let world = World::new();
    let needs = json!({"dependencies": [{"id": "base", "version": "^1.0"}]});
    world.install("user", COUNTER, needs);
    let error = world.addons.run_command("user", "go").unwrap_err();
    assert!(error.contains("base"), "{error}");
    world.install("base", COUNTER, step());
    assert!(world.addons.run_command("user", "go").is_ok());
    let addons = world.addons.set_enabled("base", false).unwrap();
    assert!(find(&addons, "user").problem.is_some());
    assert!(world.addons.run_command("user", "go").is_err());
}

#[test]
fn addons_put_in_the_folder_by_hand_start_turned_off() {
    let world = World::new();
    let source = world.source("a", COUNTER, step());
    let folder = world.folder.path().join("addons");
    fs::rename(&source, folder.join("a")).unwrap();
    let source = world.source("b", COUNTER, json!({"api_version": "2"}));
    fs::rename(&source, folder.join("b")).unwrap();
    let source = world.source("c", COUNTER, json!({}));
    fs::rename(&source, folder.join("other-name")).unwrap();

    let (addons, problems) = world.addons.load();
    assert_eq!(addons.len(), 1);
    assert!(!find(&addons, "a").enabled);
    let problems: Vec<&str> = problems.iter().map(|p| p.message.as_str()).collect();
    let [version, name] = problems[..] else {
        panic!("{problems:?}")
    };
    assert!(version.contains("API 2") && name.contains("must be called c"));
}
