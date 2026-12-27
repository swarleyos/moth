# Themes

A theme is a set of colours, fonts and sizes. **Settings > Personalisation** lists yours.

- **Make one:** run **Edit theme**. The themes that come with MOTH stay as they are, so MOTH makes a copy of those first. Changes show at once and are saved as you make them. **Undo** goes back one change at a time, until you close the editor. The editor warns when text would be hard to read on its background.
- **Share one:** choose **Export** in its ⋯ menu. MOTH writes a `.zip` file to your Downloads folder, never over another file.
- **Install one:** enter the full path of its `.zip` file or folder under **Import a theme**. MOTH checks it first, and asks before replacing a theme you have.
- **Delete one:** choose **Delete** in its ⋯ menu. Only the five files below are deleted. Anything else you keep in its folder stays.

## Files

A theme is a folder of JSON files, which you can also edit yourself. The About view shows where the themes folder is. After changing a file, run **Reload configuration** (`Ctrl+Shift+R`).

```text
themes/
└── my-theme/           the folder name is the theme's ID
    ├── theme.json      required
    ├── colors.json
    ├── typography.json
    ├── components.json
    └── terminal.json
```

Anything you leave out comes from the default theme, so a theme can be as small as one colour. The built-in themes in [`themes/`](../themes) are complete examples.

## theme.json

| Key | Meaning |
|---|---|
| `schema` | Format version. Must be `1` |
| `name` | Shown in MOTH, up to 80 characters |
| `appearance` | `dark` or `light`. Sets the look of scroll bars and lists |
| `author`, `description` | Optional |

## colors.json

Colours are written `#rgb`, `#rrggbb` or `#rrggbbaa`.

| Key | Used for |
|---|---|
| `background`, `background_raised` | The window; fields and dialogs |
| `background_hover`, `background_selected` | Items under the mouse; the current item |
| `foreground`, `foreground_strong`, `foreground_muted` | Text; headings; secondary text |
| `border` | Lines |
| `accent` | Shortcuts, headings and markers |
| `danger` | Problems and conflicts |
| `focus` | The outline around the focused item |
| `top_bar_background`, `status_bar_background`, `tab_active_background` | Those parts of the window |

## typography.json

| Key | Meaning |
|---|---|
| `font_families` | Font names in order of preference |
| `line_height` | 1 to 2.5 |

The font size is always the user's choice, in Settings.

## components.json

| Key | Meaning |
|---|---|
| `spacing` | 0.5 to 2. Multiplies every gap |
| `border_width` | 0 to 4 pixels |
| `border_radius` | 0 to 16 pixels |
| `focus_width` | 1 to 4 pixels. Never 0, so that focus stays visible |

## terminal.json

| Key | Meaning |
|---|---|
| `background`, `foreground` | Left out, these are the theme's own |
| `cursor`, `selection` | Left out, these are `accent` and `background_selected` |
| `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white` | The colours programs use |
| `bright_black` to `bright_white` | Their bright versions |

Program colours you leave out come from Lamp in a dark theme and Paper in a light one. MOTH adjusts text that would be too faint to read on its background.

## Mistakes

A theme with a mistake is left out, and MOTH shows which file is wrong and why. Unknown keys are ignored. Themes cannot contain CSS, scripts, images or links.
