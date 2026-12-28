# MOTH

A modular, keyboard-first desktop environment with a terminal-inspired interface. Local-first: no accounts, no telemetry.

**Status:** all eight phases are done: tabs, dockable panels, workspaces, profiles, command palette, themes with an editor, a keybind editor, an integrated terminal and sandboxed addons, with a launcher, a music player and an autoclicker as the first [official ones](https://github.com/swarleyos/moth-addons). MOTH does not include them: they are installed separately. Addons can also be installed from git or an optional directory, and signed by their authors. See the [roadmap](docs/architecture.md#roadmap).

## Install

Download the installer for your system from [Releases](https://github.com/swarleyos/moth/releases).

| System | File | |
|---|---|---|
| Windows 10 and 11 | `MOTH_…_x64-setup.exe` | Installs for you only, without an administrator. If WebView2 is missing, it downloads that from Microsoft. Windows warns about an unknown publisher, because the installer has no paid certificate: choose **More info**, then **Run anyway** |
| Debian 12, Ubuntu 22.04 and later | `MOTH_…_amd64.deb` | `sudo apt install ./MOTH_…_amd64.deb` |
| Other Linux | `MOTH_…_amd64.AppImage` | One file. Allow it to run as a program, then open it |

Removing MOTH keeps your configuration. [Configuration](docs/configuration.md) says where it is.

## Build

You need Node.js 24 or later, Rust 1.92 or later, and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your platform. On Linux, also the ALSA headers (`libasound2-dev` on Debian and Ubuntu).

```sh
npm install
npm run app:dev      # run with live reload
npm run app:build    # build src-tauri/target/release/moth
```

`npm run app:bundle` makes the installers for the system it runs on, in `src-tauri/target/release/bundle`.

## Test

```sh
npm run check                                      # types
npm test                                           # frontend unit tests
cargo test --manifest-path src-tauri/Cargo.toml    # backend unit tests
npm run test:smoke                                 # drives the built app; Windows only
```

Run `npm run app:build` before the smoke test. It runs up to twelve copies of MOTH at once in temporary folders, so your own configuration is not touched. Add `-- --shots <folder>` to save screenshots, or `-- --clipboard` to test copy and paste too, which uses your real clipboard. `-- --input` tests the autoclicker with real clicks and key presses: it waits until nobody is using the computer, then covers every screen for a few seconds.

The groups for the official addons need the [moth-addons](https://github.com/swarleyos/moth-addons) repository next to this one, or its path in `MOTH_ADDONS`. Without it they are skipped, and the run says so.

`node tests/performance.mjs` measures size, start, memory and terminal speed. `tests/install` has the tests of the installers, which run on GitHub's computers because they really install MOTH.

## Documentation

- [Architecture and decisions](docs/architecture.md)
- [Configuration and keybinds](docs/configuration.md)
- [Making a theme](docs/themes.md)
- [Using and making addons](docs/addons.md)
- [Publishing addons](docs/publishing.md)
- [Security](docs/security.md)
- [Making a release](docs/releasing.md)
