# Architecture

## Modules

| Path | Responsibility |
|---|---|
| `src-tauri/src/core/config.rs` | Reads, validates and saves the TOML files |
| `src-tauri/src/core/themes.rs` | Loads, checks, saves, imports and exports themes |
| `src-tauri/src/core/paths.rs` | Platform folder locations |
| `src-tauri/src/core/logging.rs` | Local log files, kept for 7 days |
| `src-tauri/src/core/clipboard.rs` | Plain text on the system clipboard |
| `src-tauri/src/core/audio.rs` | Plays one sound file at a time and reads its tags |
| `src-tauri/src/core/images.rs` | Converts one image file at a time |
| `src-tauri/src/core/mouse.rs` | Clicks, except on MOTH itself |
| `src-tauri/src/core/download.rs` | Downloads one file with the system's `curl` |
| `src-tauri/src/updates.rs` | Finds, checks and installs new versions, and signs them |
| `src-tauri/src/core/shortcuts.rs` | Shortcuts that work in other programs |
| `src-tauri/src/terminal/` | Shells: which to run, their sessions, and flow control of their output |
| `src-tauri/src/addons/` | Addons: manifests, packages, permissions, and the processes they run in. `host.rs` and `api.js` are the addon's side |
| `src-tauri/src/commands.rs` | Every backend operation the window can call |
| `src-tauri/capabilities/` | Which of those operations the window is allowed to call. Shells and the clipboard are in `terminal.json` |
| `src/stores/backend.ts` | The only frontend file that calls the backend |
| `src/stores/app.svelte.ts` | Configuration state and saving |
| `src/keybinds/` | Shortcut parsing, contexts, conflicts and the list of actions |
| `src/navigation/` | Views, tabs, history and keyboard focus |
| `src/terminal/` | Terminal panel, tabs and display |
| `src/addons/` | What addons add to the interface, and their tabs |
| `src/customize/` | Workspaces, profiles, the theme editor, and the view for them |
| `src/palette/` | Command palette and its search |
| `src/layouts/` | Tab strip, panels, status bar and the shell around them |
| `src/views/` | One component per view, and the list of settings |
| `themes/` | Built-in themes, compiled into the app |
| `src/themes/variables.ts` | Turns a theme into CSS variables |

**To add a view,** add an entry to `src/navigation/views.ts` and match it to a component in `Shell.svelte`. The sidebar, its shortcut and the start view setting follow from that list.

A view with a `parent` is reached from that one instead, as Personalisation is from Settings.

**To add a panel,** add it to `src/layouts/panels.ts`, match it to a component in `Shell.svelte` and add its defaults to `config.rs`. Its settings, docking and resizing follow.

**To add a setting,** add it to `config.rs` and `src/views/settings.ts`. The Settings view and the command palette are both built from that list.

**To add an action,** add it to `src/keybinds/actions.ts`. It then appears in the command palette and the keybind editor. Buttons and shortcuts should run the same function.

**To add something addons can ask for,** add it to `Request` in `src-tauri/src/addons/services.rs`, which makes you state its permission, then to `api.js` and `docs/addons.md`.

**To add a backend command,** write it in `commands.rs`, register it in `lib.rs`, declare it in `build.rs` and allow it in a file in `capabilities/`.

## Decisions

### The backend is closed by default
`build.rs` declares each command, so Tauri refuses any that the capability files do not allow. The window gets no built-in Tauri APIs such as filesystem, shell or window control. The content security policy blocks remote scripts and connections.

### Every input goes through one keybind engine
Components do not handle shortcuts themselves. A key press becomes a chord, the focused element gives a chain of contexts, and the keymap tries them from the inside out before the global ones. Dialogs and the palette end the chain, so nothing behind them reacts. The terminal is a context that gives nearly every key to the shell; `docs/configuration.md` has the rules.

### Files on disk are the source of truth
MOTH changes one value at a time in the file as it currently is. Comments, unknown keys and outside edits survive. Files are replaced in a single step, so a crash cannot leave half a file.

### Changes save one at a time
Each change waits for the one before it, and works out its new value only then. Pressing a shortcut five times quickly counts five times.

### Themes are data
A theme is a set of checked values: colours, font names and numbers. It cannot contain CSS, scripts or links, so installing one is safe. Themes are separate from addons.

### Workspaces and profiles
- **Addons are shared by all profiles.** Otherwise, switching could bring back a permission that the user took away.
- **The default profile is the configuration folder itself,** so files from before profiles existed keep working.
- **Workspaces do not include terminals.** Their programs cannot be saved, and opening a workspace should not end them.

### The theme editor
- **Built-in themes are copied, never changed.** They are part of the app.
- **Edited and imported themes pass the same checks** as those in the themes folder. From a zip file, MOTH reads only the five files a theme can have, and never uses a name from it as a path.

### The terminal
- **Real terminals.** `portable-pty` provides ConPTY on Windows and PTYs on Linux. xterm.js draws them, and loads only when the first terminal opens.
- **The window cannot choose what runs.** It asks for "a terminal". Rust reads the shell from the user's settings. This is its own capability, which must never be given to a window that runs addon code.
- **Output waits for the window.** The window reports what it has shown. If it falls behind, Rust stops reading and the program has to wait, so a flood cannot use up memory or freeze MOTH.
- **Terminals outlive their panel.** Hiding or moving it changes nothing for the shell. Closing a terminal, reloading the page or quitting MOTH ends the programs in it.
- **Ctrl+C.** Windows can start a program with Ctrl+C switched off, and everything it starts inherits that. MOTH switches it back on at startup.
- **Links are copied, not opened,** because opening one would leave MOTH.

### No telemetry code
There is no network client, analytics or crash reporter in MOTH's code. Addons, the addon directory and updates are downloaded by the system's `curl` or the user's own `git`, only when they press a button. The smoke test fails if the page makes an outside request. It observes the page only, not the operating system's web runtime (WebView2 or WebKitGTK), which MOTH does not control.

### Updates
- **Only by hand.** MOTH never looks for a new version by itself, not even once after an update. A user who never presses the button never connects.
- **Signed by a person, not by a server.** `update.json` lists each installer with its size and hash, and is signed with the project's key on the maintainer's own computer. The key is never on GitHub, so somebody who takes over the repository cannot send out an update.
- **Our own small updater, not Tauri's.** That one brings an HTTP client into MOTH, and a second kind of key. This one uses the same download and signature code as addons. A signature for one can never count for the other.
- **Never back.** Only a higher version is accepted, so an old one with a known hole cannot be offered again.
- **Linux packages are left to the user,** because installing one needs an administrator. MOTH never asks for those rights.

### Window
- **MOTH draws its own title bar.** The tab strip has the window buttons, and dragging any empty part of it moves the window. The system still handles moving, and resizing at the edges. The page may only move, minimize and maximize its own window, and `minWidth` and `minHeight` still apply.
- **Known limit.** Windows 11 shows its snap layouts when pointing at a system maximize button, and not for this one.

### Addons
- **Each addon runs in its own process.** MOTH starts another copy of itself with `--addon-host`, which opens no window and runs the script in QuickJS. The spec rules out the main webview. An iframe would still be inside it, and a second webview brings a whole browser that would need closing off. QuickJS starts with nothing but the language.
- **The only way out is a message to MOTH.** `services.rs` lists every request with the permission it needs, and checks what the user currently allows on each call. Neither the script nor the window is trusted to do it.
- **GitHub without git.** GitHub offers every repository as a zip file, which the system's `curl` can get, so users need not install git for it. Other servers have no common way to do this, so MOTH uses git there, and for private repositories.
- **Git addresses are HTTPS only,** without a name or password in them. Git's other kinds of address can read local files or run programs. Downloads take the repository's files as they are: no submodules, hooks or links, and never a password prompt. Then the same checks apply as for a zip file.
- **Programs are opened by their place in the system's list,** never by a path or command from an addon, so `programs.open` cannot become a way to run anything.
- **Tabs are data.** An addon describes blocks, Rust checks them and MOTH draws them. That keeps addon code and markup out of the window, and makes every addon work by keyboard and follow the theme. The cost is that addons cannot have their own look, so the `styles/` folder in the spec's suggested layout has no use.
- **Manifests say what an addon adds,** so MOTH can show its tabs, commands, shortcuts and settings without running it.
- **Failures stay in that process.** Scripts have limits on time and memory. If the process hangs or dies, MOTH ends it, says so and offers to start it again.
- **Signatures compare authors, they do not vouch for them.** Permissions survive an update only if both copies are signed with the same key. There is no authority behind the keys, because that would need accounts or a central service. Only the project's own keys, which are built in, get the label "official", and even those addons get no permission by themselves.
- **A broken signature is never treated as a missing one.** MOTH refuses such a package, and says so if an installed addon was changed.
- **A directory is a file in a git repository.** It needs no server of ours, and no account. MOTH gets the whole list and searches it locally, so there are no searches to log. The official addons are listed the same way, and must also be signed with the project's key.
- **A directory lists keys, not packages.** Whoever keeps the list, or takes over an addon's repository, cannot swap an addon without its author's key.
- **No statistics or ratings.** They need a server that somebody runs, and ratings without accounts are easy to fake. Nothing for them is built in.
- **Known limit.** The process runs as the user, without further restrictions from the operating system. A flaw in QuickJS itself could let a hostile addon out. Restricting the process as well would guard against that.
- **Official addons live in [a repository of their own](https://github.com/swarleyos/moth-addons)** and use only the documented API. MOTH does not include or name them. All it has is that repository's address and the project's public key, in `official.json`. What they needed was added as services that any addon can ask for.
- **Files go by setting, not by path.** An addon names one of its `folder` settings, which only the user can fill in, and Rust checks that a file really is inside. A path from an addon would mean trusting it with the whole disk.
- **MOTH plays sound and keeps time,** in `session.rs`, because the script has neither. Both end with the addon's process, and sound ends when its permission is taken away.
- **MOTH converts images** in `images.rs`, so an addon gets neither their contents nor a way to write files of its own. It can only add images, in folders the user chose. Videos would need FFmpeg, a separate program of over 100 MB, and were left out.
- **Clicks never land on MOTH.** Otherwise an addon could tick its own permissions. It also means that a clicking addon can always be stopped with the mouse.
- **Shortcuts for other programs** are registered with the system only while an addon that may have them is on, and are given back while the user records a new shortcut.
- **Clicking is Windows only.** On Linux it needs a different way for X11 and for each kind of Wayland desktop. Shortcuts for other programs use X11 there, so they will not work under Wayland.
- **Bars are the user's choice.** An addon can show a bar below every tab, but only behind a setting that starts off, and with its name on it.
- **Left out until something needs them:** other addon panels, events, and access to the contents of files or to programs. Each can be added to API 1, with its own permission where it reaches outside the addon.

## Measurements

Version 0.8.0 on the Windows 11 computer it was made on, with `node tests/performance.mjs`:

| | |
|---|---|
| Installer, program | 4.1 MB, 17 MB |
| Start, until something shows | 0.6 s, and 1.2 s the very first time |
| Memory, with everything WebView2 starts | 79 MB |
| Processor while idle | 0.5 % of one core |
| Terminal | 200,000 lines in 6 to 7 s, while the window never stops reacting for longer than 10 ms |

## Roadmap

1. Foundation (done)
2. Tabs, panels, command palette, theme loading, keybind editor (done)
3. Integrated terminal (done)
4. Addon framework (done)
5. First official addons (done): Launcher, Music and Autoclicker, and later Converter. Files was left out for now
6. Advanced customisation (done)
7. Addon ecosystem (done): signing, a tool for authors and an optional directory. Statistics and ratings were left out
8. Release preparation (done): installers, signed updates, a [security review](security.md) and measurements
