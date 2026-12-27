# Configuration

MOTH's configuration is a few TOML files that you can edit in any text editor. The About view shows where they are. The same options are in the Settings view, which leads to Personalisation, Keybinds and Addons.

| Platform | Configuration | Themes | Logs |
|---|---|---|---|
| Windows | `%APPDATA%\MOTH\config` | `%APPDATA%\MOTH\themes` | `%LOCALAPPDATA%\MOTH\logs` |
| Linux | `$XDG_CONFIG_HOME/moth` (`~/.config/moth`) | `$XDG_DATA_HOME/moth/themes` | `$XDG_DATA_HOME/moth/logs` (`~/.local/share/moth/logs`) |

Set the `MOTH_HOME` environment variable to keep everything in one folder of your choice. Exported themes then go to its `exports` folder instead of Downloads. Next to the themes folder are `addons`, with installed addons, and `addon-data`, with what they have stored. To back up MOTH, copy the configuration folder and these three.

After editing a file, run **Reload configuration** (`Ctrl+Shift+R`). `general.start_view` applies the next time MOTH starts.

## settings.toml

| Key | Default | Meaning |
|---|---|---|
| `general.start_view` | `"home"` | View to open: `home`, `settings`, `keybinds`, `addons`, `about`, or an addon's tab such as `addon.tally.main`. `workspace:Name` opens a workspace |
| `general.open_terminal` | `true` | Show the terminal each time MOTH starts. A workspace that opens on start decides for itself |
| `interface.theme` | `"default"` | A theme's folder name. Built in: `default` (Lamp) and `paper`. See [themes](themes.md) |
| `interface.font_family` | `""` | An installed font. Empty uses the theme's |
| `interface.font_size` | `14` | 10 to 24 |
| `network.downloads` | `true` | Whether MOTH may download addons and updates when you ask it to |
| `network.directory` | `""` | The git address of an [addon directory](addons.md#from-a-directory). Empty for none |

### Terminal

| Key | Default | Meaning |
|---|---|---|
| `terminal.shell` | `""` | A program name or full path. Empty uses PowerShell 7, Windows PowerShell or cmd, whichever is found first; on Linux, `$SHELL` |
| `terminal.shell_args` | `[]` | Arguments for the shell. Only in this file |
| `terminal.start_directory` | `""` | Where shells start. `~` works. Empty means your home folder |
| `terminal.font_family` | `""` | Empty uses the interface's font |
| `terminal.font_size` | `14` | 10 to 24 |
| `terminal.scrollback` | `5000` | Lines kept above the screen, up to 50000 |

Shell and folder changes apply to terminals you open afterwards. For Git Bash:

```toml
[terminal]
shell = 'C:\Program Files\Git\bin\bash.exe'
shell_args = ["--login", "-i"]
```

## layout.toml

| Key | Default | Meaning |
|---|---|---|
| `sidebar.visible` | `true` | Show the sidebar |
| `sidebar.width` | `220` | 160 to 480 pixels |
| `sidebar.position` | `"left"` | `left` or `right` |
| `sidebar.order` | `[]` | IDs of the views that come first. The rest follow in their usual order. To change it, drag views in the sidebar, or press `Alt+ArrowUp` and `Alt+ArrowDown` on one |
| `sidebar.hidden` | `[]` | IDs of views to leave out. They still open from Home, the command palette and their shortcuts |
| `panels.terminal.visible` | `true` | Show the terminal |
| `panels.terminal.size` | `280` | 120 to 600 pixels |
| `panels.terminal.position` | `"bottom"` | `bottom`, `left` or `right` |
| `panels.shortcuts.visible` | `false` | Show the panel listing the shortcuts that work right now |
| `panels.shortcuts.size` | `220` | 120 to 600 pixels |
| `panels.shortcuts.position` | `"bottom"` | `bottom`, `left` or `right` |
| `status_bar.visible` | `true` | Show the status bar |
| `status_bar.position` | `"bottom"` | `top` or `bottom` |
| `status_bar.workspace` | `true` | Show the current workspace in it |
| `status_bar.context` | `true` | Show the focused context in it |
| `status_bar.hints` | `true` | Show shortcut hints in it |
| `status_bar.terminal` | `true` | Show how many terminals are open in it |
| `status_bar.tab` | `true` | Show the tab position in it |

**Reset layout** in the command palette puts all of these back.

## workspaces.toml

A workspace is a set of open tabs with the layout around them: sidebar, panels and status bar. Save, open and delete them in **Settings > Personalisation**. Each is also in the command palette, and can have its own shortcut, as `workspace.open.Name`.

- Opening a workspace replaces the open tabs and the layout. What you change afterwards is not saved to it until you run **Save tabs and panels to the current workspace**.
- Terminals are left alone. Programs running in them are not part of a workspace.
- Tabs of addons that are off or removed are left out.

## Profiles

A profile has its own settings, layout, shortcuts and workspaces. Create, switch and delete them in **Settings > Personalisation**, or switch in the command palette. A new one starts as a copy of the one in use.

Addons, what you allow them, their settings, and themes are the same in every profile, so switching never allows an addon more.

The default profile is the configuration folder itself. The others are folders in `profiles` inside it, with the same files. `profile.toml` holds the name of the one in use.

## keybinds.toml

The easiest way to change shortcuts is the Keybinds view: choose an action, then record a key. **Find by pressing** shows what a shortcut does. Escape cancels recording, so to assign Escape itself, edit this file.

List only the actions you want to change. Your list replaces that action's default shortcuts.

```toml
[bindings]
"layout.toggle_sidebar" = ["Ctrl+B", "F9"]
"list.next" = ["ArrowDown", "J"]
"app.quit" = []
```

The Keybinds view shows each action's ID when you open it.

**Writing shortcuts**

- Modifiers are `Ctrl`, `Alt`, `Shift` and `Meta`. Case and order do not matter.
- Name a symbol by the character it types: `?`, not `Shift+/`.
- Other keys use names such as `ArrowUp`, `Enter`, `Escape`, `Space`, `PageDown` and `F1`.
- Sequences such as `g g` are not supported yet.

**Contexts**

| Context | Applies when focus is in |
|---|---|
| `navigation` | the sidebar, or a list in the main area |
| `content` | the main area |
| `panel` | the shortcuts panel, or the terminal's tabs |
| `terminal` | a terminal |
| `text` | a text field or list box |
| `search` | an addon's search field, before `text` |
| `palette` | the command palette |
| `dialog` | a dialog |
| `global` | anywhere, after the focused contexts have been tried |

Contexts can be nested: a list in the main area is tried as `navigation`, then `content`, then `global`. While the palette or a dialog is open, only its own shortcuts work.

Keys that type a character never trigger a shortcut in a text field. Shortcuts from outside the field need `Ctrl`, `Alt` or `Meta`, unless they are a function key or `Escape`.

**In the terminal,** programs get nearly every key. MOTH takes only:

- shortcuts in the `terminal` context
- global shortcuts with `Ctrl+Shift` or `Meta`, which terminal programs cannot receive
- the shortcut for **Toggle terminal**, whatever it is

So `Ctrl+P` goes to the shell, while `Ctrl+Shift+P` opens the command palette.

**Conflicts:** two actions conflict when they share a shortcut in the same context. Your own binding beats a default, and the Keybinds view lists every conflict.

Shortcuts for addons use IDs such as `addon.tally.count-all` for a command and `view.addon.tally.main` for a tab.

## addons.toml

Shared by all profiles. What you decided about each [addon](addons.md). The Addons and Settings views change this file for you.

```toml
[addons.tally]
enabled = true
permissions = ["notifications"]   # what you allowed, not what it asks for

[addons.tally.settings]
step = 5
```

An addon that is not listed is off, with nothing allowed. Values an addon would not accept fall back to its defaults. Edits apply after **Reload configuration**.

## When a file has a mistake

- **A file MOTH cannot read:** MOTH uses defaults for that file, shows the problem and leaves the file alone. If you then change one of its settings in MOTH, the old file is first copied to `<name>.toml.invalid`.
- **A number out of range:** MOTH uses the nearest allowed value and shows a message.
- **An unknown key:** MOTH ignores it and keeps it when saving.
