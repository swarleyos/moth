# MOTH

A modular, keyboard-first desktop environment with a terminal-inspired interface. Local-first: no accounts, no telemetry.

**Status:** Phase 7 is done: tabs, dockable panels, workspaces, profiles, command palette, themes with an editor, a keybind editor, an integrated terminal and sandboxed addons, with a launcher, a music player and an autoclicker as the first [official ones](https://github.com/swarleyos/moth-addons). MOTH does not include them: they are installed separately. Addons can also be installed from git or an optional directory, and signed by their authors. See the [roadmap](docs/architecture.md#roadmap).

## Build

You need Node.js 24 or later, Rust 1.92 or later, and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your platform. On Linux, also the ALSA headers (`libasound2-dev` on Debian and Ubuntu).

```sh
npm install
npm run app:dev      # run with live reload
npm run app:build    # build src-tauri/target/release/moth
```

Installers are not set up yet (Phase 8).

## Test

```sh
npm run check                                      # types
npm test                                           # frontend unit tests
cargo test --manifest-path src-tauri/Cargo.toml    # backend unit tests
npm run test:smoke                                 # drives the built app; Windows only
```

Run `npm run app:build` before the smoke test. It runs eleven copies of MOTH at once in temporary folders, so your own configuration is not touched. Add `-- --shots <folder>` to save screenshots, or `-- --clipboard` to test copy and paste too, which uses your real clipboard. `-- --input` tests the autoclicker with real clicks and key presses: it waits until nobody is using the computer, then covers every screen for a few seconds.

The groups for the official addons need the [moth-addons](https://github.com/swarleyos/moth-addons) repository next to this one, or its path in `MOTH_ADDONS`. Without it they are skipped, and the run says so.

## Documentation

- [Architecture and decisions](docs/architecture.md)
- [Configuration and keybinds](docs/configuration.md)
- [Making a theme](docs/themes.md)
- [Using and making addons](docs/addons.md)
- [Publishing addons](docs/publishing.md)
