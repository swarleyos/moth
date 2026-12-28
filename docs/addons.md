# Addons

An addon is a folder, or a zip file of one, with a manifest and a script. It can add tabs, commands, shortcuts and settings to MOTH. This describes addon API version 1.

## Using addons

Open **Addons** (`Ctrl+4`), enter the full path of a package or the address of a git repository, and press **Install**. It starts turned off, with nothing allowed. Tick the permissions you agree to, then choose **Turn on**. The list of addons also has a toggle for each one, which you reach from its row with `Tab`.

You can change permissions at any time, and it takes effect at once. **Remove** also deletes the addon's settings and data.

Permissions limit what an addon can do, not whether it is honest about what it does with them. If an addon is signed, MOTH can tell whether an update comes from the same author, but not who that is. [Publishing addons](publishing.md#what-moth-does-with-it) has the details.

### From git

Enter the address that starts with `https://`, such as `https://example.com/someone/addon`. For GitHub you need nothing else. Other servers, and private repositories, need [git](https://git-scm.com) on your computer. `addon.json` must be at the top of the repository, or in its only folder. For any other folder, add it to the end: `https://example.com/someone/addons#music`.

MOTH downloads the newest files of the main branch and treats them like any other package. It remembers the address, and **Update from git** in the addon's window downloads it again. An update turns the addon off until you have checked its permissions, unless both versions are signed by the same author.

MOTH only connects when you press one of these buttons, and never looks for updates by itself. The server sees your IP address, as with any download. To rule out downloads, turn off **Allow downloading addons and updates** in Settings.

### From a directory

A directory is a list of addons that somebody keeps in a git repository. MOTH does not come with one. To use one, enter its address in **Settings › Network › Addon directory**, open **Addon directory** in the Addons view and press **Get the list**. MOTH keeps the list, so you can search it offline, and only gets a newer one when you press the button. What you search for stays on your computer.

### Where they are

Addons live in the `addons` folder shown in the Addons view. You can also put a folder there yourself and run **Reload configuration**.

### Official addons

MOTH comes without any addons. Those made by the MOTH project are in a git repository of their own. Open **Official addons** in the Addons view, press **Get the list** and choose one. MOTH only shows addons there that are signed with the project's key. They come from [moth-addons](https://github.com/swarleyos/moth-addons).

## Making one

`addon.json`:

```json
{
  "id": "hello",
  "name": "Hello",
  "version": "1.0.0",
  "author": "You",
  "description": "Says hello.",
  "api_version": "1",
  "entry": "main.js",
  "permissions": ["notifications"],
  "tabs": [{ "id": "main", "title": "Hello" }],
  "commands": [{ "id": "greet", "title": "Greet" }],
  "keybinds": [{ "command": "greet", "keys": ["Ctrl+Alt+H"] }],
  "settings": [{ "key": "name", "label": "Your name", "type": "text", "default": "moth" }]
}
```

`main.js`:

```js
let greetings = moth.storage.get("greetings") ?? 0;

function greet() {
  greetings += 1;
  moth.storage.set("greetings", greetings);
  moth.notifications.show(`Hello, ${moth.settings.get("name")}!`);
}

moth.commands.on("greet", greet);

moth.tabs.on("main", {
  render: () => [
    moth.ui.text(`Greeted ${greetings} times`),
    moth.ui.button("Greet", "greet"),
  ],
  actions: { greet },
});
```

[Tally](../examples/addons/tally) is a fuller example. While you work on an addon, edit its copy in the `addons` folder and run **Reload configuration** (`Ctrl+Shift+R`) to restart it. `console.log` and errors go to MOTH's log.

## The manifest

| Key | Meaning |
|---|---|
| `id` | Lower-case words joined by hyphens. Also the name of its folder |
| `name`, `author`, `description` | Shown to the user. One line each |
| `version` | Such as `1.2.0` |
| `api_version` | `"1"` |
| `minimum_moth_version` | Optional. Older versions of MOTH refuse the addon |
| `entry` | The script to run. It is one file, so bundle your code if you split it up |
| `permissions` | See [Permissions](#permissions) |
| `dependencies` | Addons that must be installed and on: `{ "id": "other", "version": "^1.0" }` |
| `tabs`, `commands` | `{ "id": "…", "title": "…" }`. A tab can be a [bar](#tabs) instead. A command can add `"everywhere": true`, see `shortcuts.global` |
| `keybinds` | Default shortcuts: `{ "command": "…", "keys": ["…"] }` |
| `settings` | See below |

Everything after `entry` is optional. MOTH refuses keys it does not know, so that a typing mistake does not go unnoticed.

**Shortcuts** need `Ctrl`, `Alt` or `Meta`, and cannot be editing keys such as `Ctrl+C`. Others are ignored. MOTH's own shortcuts win over them. The user can change them like any other.

**Settings** appear in MOTH's Settings view. Each has a `key`, `label`, `type` and `default`:

| `type` | Also needs |
|---|---|
| `toggle`, `text` | |
| `number` (whole numbers) | `min`, `max` |
| `choice` | `options`: a list of `{ "value": "…", "label": "…" }` |
| `folder` | Nothing, and no `default`: only the user can choose it. Empty until then |

## The API

| Call | Permission |
|---|---|
| `moth.commands.on(id, run)` | |
| `moth.tabs.on(id, { render, actions })` | |
| `moth.tabs.open(id)` shows one of the addon's tabs, and MOTH if it is behind other windows. Only right after the user pressed something | |
| `moth.settings.get(key)` | |
| `moth.settings.open(key)` takes the user to a setting. Only right after they pressed something | |
| `moth.timers.every(milliseconds, run)` returns an ID for `moth.timers.stop(id)` | |
| `moth.storage.get(key)`, `.set(key, value)`, `.remove(key)` keep JSON values, up to 1 MB in all | |
| `moth.notifications.show(text)` | `notifications` |
| `moth.clipboard.read()` | `clipboard.read` |
| `moth.clipboard.write(text)` | `clipboard.write` |
| `moth.files.list(folder, endings)` returns `{ files, complete }` | `files.list` |
| `moth.audio.play(folder, path)` returns `{ title, artist, album, duration }`, each of which can be `null` | `audio.play` |
| `moth.audio.pause()`, `.resume()`, `.stop()`, `.seek(seconds)`, `.setVolume(0 to 1)` | `audio.play` |
| `moth.audio.status()` returns `{ state, position }`, where `state` is `"playing"`, `"paused"` or `"stopped"` | `audio.play` |
| `moth.audio.onEnd(run)` runs when a sound has played to its end | |
| `moth.images.convert(folder, path, { format, quality, to })` returns `{ name, before, after }`: the new file's name, and both sizes in bytes | `images.convert` |
| `moth.mouse.click(button, { double })` with `"left"`, `"right"` or `"middle"`. Returns `false`, without clicking, while the pointer is over MOTH | `mouse.click` |
| `moth.programs.list()` returns `{ id, name }` for each installed program, by name. Windows only so far | `programs.open` |
| `moth.programs.open(id)` opens one of them. Only right after the user pressed something | `programs.open` |
| `moth.version`, `moth.apiVersion` | |

These return their result directly, not a promise. They throw an error if something goes wrong or the user has not allowed it, so an addon can catch that and go on.

### Files and sound

`folder` is the key of a `folder` setting, not a path, so an addon only reaches folders that the user chose. `files.list` also looks in the folders inside it, and returns paths such as `Album/song.mp3`. It leaves out hidden files and does not follow links. `complete` is `false` if there was too much to list (20,000 files).

An addon plays one sound at a time: MP3, FLAC, Ogg Vorbis, WAV or M4A. It never gets the contents of a file.

### Images

`moth.images.convert` saves a copy of an image in another format: `"png"`, `"jpg"`, `"webp"`, `"gif"`, `"bmp"` or `"tiff"`. It reads the same formats. `quality` is from 1 to 100, for JPEG only, and 85 if you leave it out. `folder` and `path` are as for `files.list`. `to` is the key of another `folder` setting to save in. Without it, the copy goes next to the original.

It never replaces a file: if the name is taken, the copy gets a number. Of an animation it takes the first picture. The addon waits until the image is done, so convert several from a timer, one each time, to keep the tab responsive.

### Timers

A timer runs every 10 ms at the fastest. A turn that comes while the addon has not started on the last one is left out, so they do not pile up. A timer whose function fails is stopped. An addon can have 20.

### Tabs

`render` returns a list of blocks. MOTH calls it after every command, action, timer and settings change, and updates what differs.

| Block | Its action receives |
|---|---|
| `moth.ui.heading(text)` | |
| `moth.ui.text(text, tone)`, with the tone `"muted"`, `"danger"` or none | |
| `moth.ui.button(label, action, { focus })` | nothing |
| `moth.ui.input(label, value, action, { focus })` | the text |
| `moth.ui.search(label, value, action, enter)`, a field whose action follows every change. `enter` is the action for the Enter key, and `↓` goes to the list below. Show the text it received as its `value`, or an empty one to clear it | the text |
| `moth.ui.slider(label, value, { min, max, step, detail, live }, action)`, from 0 to 100 in steps of 1 unless you say otherwise. `detail` is text beside it. `live` is an optional action that follows the slider while it is dragged, up to about 20 times a second. `action` still runs when the user lets go | the number |
| `moth.ui.checkbox(label, checked, action)` | `true` or `false` |
| `moth.ui.choice(label, value, options, action)`, with options like `{ value, label }` | the chosen `value` |
| `moth.ui.list(label, items, action, menu)`, with items like `{ id, title, detail, current }`. A `current` item stands out | the item's `id` |
| `moth.ui.columns(side, main)`, with a list of blocks for each side | |

`focus: true` moves focus to a button or field when it appears, for something the user has just asked for. A `search` always does this. Opening the tab with `moth.tabs.open` moves focus there again.

**Menus.** `menu` is a list like `{ label, action, value }`. It adds a `⋯` button to every item, which also opens with `M`, `Shift+F10` or the right mouse button. The action receives `{ item, value }`, where `item` is the item's `id`.

**Columns** fill the height of the tab, and each side scrolls by itself. Blocks after them stay at the bottom, such as the controls of a player. A tab can have columns once, and they cannot hold other columns.

**Bars.** A tab in the manifest with `"bar": "key"` is not a tab but a bar below every tab, such as the controls of a player. `key` is one of the addon's `toggle` settings, which must be off by default, so only the user can show it. Register it with `moth.tabs.on` like any other tab. Keep it to a few blocks: they share a line. `focus` does nothing in it.

Actions are names from the tab's `actions`. Blocks are only data: they cannot hold HTML, styles or scripts. MOTH draws them, so every addon works by keyboard and follows the user's theme.

### Lifetime

An addon starts when the user first opens its tab or runs its command, not when MOTH starts. If the user has turned on its bar, it does start with MOTH. It runs until it is turned off, the configuration is reloaded or MOTH closes. Keep what matters in `moth.storage`.

| Limit | |
|---|---|
| Time for one command, action, timer or start, without waiting for MOTH | 5 seconds |
| Memory | 64 MB |
| Requests to MOTH in one go | 1000 |
| One tab | 1000 blocks, 5000 list items |
| Package | 500 files, 20 MB |

An addon that goes over a limit in time or requests is ended. The user can start it again.

## Permissions

| Permission | Level | Lets the addon |
|---|---|---|
| (none) | 0 | Show tabs, add commands and settings, keep its own data |
| `notifications` | 1 | Show messages in the corner of the window |
| `clipboard.read` | 1 | Read copied text whenever it runs |
| `clipboard.write` | 1 | Replace copied text |
| `audio.play` | 1 | Play sound files from folders the user chose for it |
| `files.list` | 2 | See the names of files in those folders |
| `images.convert` | 2 | Convert images in those folders, and save the new files in them. It cannot change or replace a file |
| `programs.open` | 2 | See which programs are installed, and open one right after the user has pressed something in the addon |
| `shortcuts.global` | 2 | Have the shortcuts of commands with `"everywhere": true` work in other programs |
| `mouse.click` | 3 | Click wherever the pointer is, except on MOTH. That can press any button in other programs |

Shortcuts that work everywhere need `Ctrl`, `Alt` or `Meta`, or must be a function key. MOTH says so if another program already has one. An addon only learns that its command ran, not which keys were pressed.

Programs come from the system's own list, and are opened by their `id` in it. An addon cannot open a file, add arguments or run a command.

There is no permission for reading or changing the contents of files, the network or the terminal, because the API has nothing for them. A manifest that asks for an unknown permission is refused.

Replacing an addon with another package turns it off and takes its permissions away, because anyone can make a package with the same ID. If both are signed with the same key, it stays on and keeps those it still asks for.

## Compatibility

Addons written for API 1 keep working in every version of MOTH that has API 1. New calls and manifest keys may be added to it, and an addon that uses them sets `minimum_moth_version`. MOTH 0.2.0 added timers, files, sound, clicking, shortcuts for other programs, `folder` settings and `choice` blocks. MOTH 0.3.0 added `slider` and `columns` blocks, menus and `current` items in lists, and `focus`. MOTH 0.4.0 added programs and `search` blocks, and `moth.tabs.open` brings MOTH's window to the front. MOTH 0.6.0 added bars, and `live` for sliders. MOTH 0.9.0 added converting images. A change that would break addons gets a new API version.
