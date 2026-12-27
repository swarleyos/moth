import { PANELS } from "../layouts/panels";
import { addons } from "../addons/addons.svelte";
import { WORKSPACE_PREFIX } from "../customize/customize.svelte";
import { navigation } from "../navigation/navigation.svelte";
import { app } from "../stores/app.svelte";
import type { Layout, Limits } from "../stores/backend";

interface Base<Kind extends string, Value> {
  id: string;
  label: string;
  section: string;
  kind: Kind;
  get: () => Value;
  set: (value: Value) => Promise<unknown>;
}

export type Field =
  | Base<"toggle", boolean>
  | (Base<"text", string> & { placeholder: string })
  | (Base<"number", number> & { limits: () => Limits; step: number })
  | (Base<"choice", string> & { options: () => { value: string; label: string }[] });

const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

const statusItem = (item: Exclude<keyof Layout["status_bar"], "position">, label: string): Field => ({
  id: item === "visible" ? "status-visible" : `status-${item}`,
  label,
  section: "Status bar",
  kind: "toggle",
  get: () => app.config.layout.status_bar[item],
  set: (value) => app.setLayout(`status_bar.${item}`, value),
});

/** A terminal setting that is free text. Shell and folder apply to terminals opened from then on. */
const terminalText = (key: "shell" | "start_directory" | "font_family", label: string, placeholder: string): Field => ({
  id: `terminal-${key.replace("_", "-")}`,
  label,
  section: "Terminal",
  kind: "text",
  placeholder,
  get: () => app.config.settings.terminal[key],
  set: (value) => app.setSetting(`terminal.${key}`, value.trim()),
});

const terminalNumber = (
  key: "font_size" | "scrollback",
  label: string,
  step: number,
  limits: () => Limits,
): Field => ({
  id: `terminal-${key.replace("_", "-")}`,
  label,
  section: "Terminal",
  kind: "number",
  limits,
  step,
  get: () => app.config.settings.terminal[key],
  set: (value) => app.setSetting(`terminal.${key}`, value),
});

const FIELDS: readonly Field[] = [
  {
    id: "start-view",
    label: "Open on start",
    section: "Startup",
    kind: "choice",
    options: () => [
      ...navigation.views.map((view) => ({ value: view.id, label: view.title })),
      ...Object.keys(app.config.workspaces).map((name) => ({
        value: WORKSPACE_PREFIX + name,
        label: `Workspace: ${name}`,
      })),
    ],
    get: () => app.config.settings.general.start_view,
    set: (value) => app.setSetting("general.start_view", value),
  },
  {
    id: "open-terminal",
    label: "Open the terminal on start",
    section: "Startup",
    kind: "toggle",
    get: () => app.config.settings.general.open_terminal,
    set: (value) => app.setSetting("general.open_terminal", value),
  },
  {
    id: "theme",
    label: "Theme",
    section: "Interface",
    kind: "choice",
    options: () => app.themes.map((theme) => ({ value: theme.id, label: theme.name })),
    get: () => app.theme.id,
    set: (value) => app.setSetting("interface.theme", value),
  },
  {
    id: "font-family",
    label: "Font",
    section: "Interface",
    kind: "text",
    placeholder: "From the theme",
    get: () => app.config.settings.interface.font_family,
    set: (value) => app.setSetting("interface.font_family", value.trim()),
  },
  {
    id: "font-size",
    label: "Font size",
    section: "Interface",
    kind: "number",
    limits: () => app.config.font_size_limits,
    step: 1,
    get: () => app.config.settings.interface.font_size,
    set: (value) => app.setSetting("interface.font_size", value),
  },
  terminalText("shell", "Shell", "Automatic"),
  terminalText("start_directory", "Start folder", "Home folder"),
  terminalText("font_family", "Terminal font", "Same as interface"),
  terminalNumber("font_size", "Terminal font size", 1, () => app.config.font_size_limits),
  terminalNumber("scrollback", "Lines of scrollback", 500, () => app.config.scrollback_limits),
  {
    id: "network-downloads",
    label: "Allow downloading addons and updates",
    section: "Network",
    kind: "toggle",
    get: () => app.config.settings.network.downloads,
    set: (value) => app.setSetting("network.downloads", value),
  },
  {
    id: "network-directory",
    label: "Addon directory",
    section: "Network",
    kind: "text",
    placeholder: "None, or https://…",
    get: () => app.config.settings.network.directory,
    set: (value) => app.setSetting("network.directory", value.trim()),
  },
  ...PANELS.flatMap(({ id, title, positions }): Field[] => [
    {
      id: `${id}-visible`,
      label: `Show ${title.toLowerCase()}`,
      section: title,
      kind: "toggle",
      get: () => app.panel(id).visible,
      set: (value) => app.setPanel(id, "visible", value),
    },
    {
      id: `${id}-position`,
      label: `${title} position`,
      section: title,
      kind: "choice",
      options: () => positions.map((value) => ({ value, label: capitalize(value) })),
      get: () => app.panel(id).position,
      set: (value) => app.setPanel(id, "position", value),
    },
    {
      id: `${id}-${id === "sidebar" ? "width" : "size"}`,
      label: `${title} ${id === "sidebar" ? "width" : "size"}`,
      section: title,
      kind: "number",
      limits: () => app.panel(id).limits,
      step: 10,
      get: () => app.panel(id).size,
      set: (value) => app.setPanel(id, "size", value),
    },
  ]),
  statusItem("visible", "Show status bar"),
  {
    id: "status-position",
    label: "Status bar position",
    section: "Status bar",
    kind: "choice",
    options: () => ["top", "bottom"].map((value) => ({ value, label: capitalize(value) })),
    get: () => app.config.layout.status_bar.position,
    set: (value) => app.setLayout("status_bar.position", value),
  },
  statusItem("workspace", "Show current workspace"),
  statusItem("context", "Show focus context"),
  statusItem("hints", "Show shortcut hints"),
  statusItem("terminal", "Show number of terminals"),
  statusItem("tab", "Show tab position"),
];

/** Every setting. The Settings view and the command palette are both built from this. */
export const allFields = (): readonly Field[] => [...FIELDS, ...addons.fields];

export const fieldElementId = (field: Field): string => field.id;
