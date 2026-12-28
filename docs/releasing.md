# Making a release

GitHub builds and tests the installers. You sign them on your own computer, so that the private key never leaves it.

1. Set the new version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. Run `npm install` and `npm run app:build`, which update the lock files.
2. Push it to a branch called `release/<version>`. GitHub then runs every test, builds the installers, and installs, starts and removes MOTH on fresh computers.
3. When all of that has passed, merge the branch and push a tag such as `v0.8.0`. GitHub repeats the steps and makes a **draft** release with the installers.
4. Download the installers from the draft into an empty folder, and sign them:

   ```sh
   src-tauri/target/release/examples/moth-addon release <folder> 0.8.0 <key file>
   ```

   This writes `update.json` into the folder.
5. Add `update.json` to the draft, then publish it. Without this file, MOTH says that no version has been published.
6. If official addons need this version, [publish them](publishing.md#official-addons) now, and not before. Until then, the tests on GitHub skip those that are new.

## Where MOTH looks

`updates` in `src-tauri/official.json` is the address of the folder with `update.json` and the installers. For releases on GitHub, that is `https://github.com/<owner>/<repository>/releases/latest/download`. The repository must be public, or nobody else can download from it. While there is no address, MOTH does not show **Check for updates**.

## What each system does

| Installed from | An update |
|---|---|
| Windows installer | Closes MOTH, installs and opens it again |
| AppImage | Replaces the file, for the next start |
| `.deb` package | Saves the new package to Downloads and shows the command to install it |
