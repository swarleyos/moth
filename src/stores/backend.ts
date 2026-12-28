import { invoke, type Channel } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type { KeyChanges } from "../keybinds/keymap";
import type { Position } from "../layouts/panels";

/** Mirrors the types in src-tauri/src/core. */
export interface Settings {
  general: { start_view: string; open_terminal: boolean };
  interface: { theme: string; font_family: string; font_size: number };
  terminal: {
    shell: string;
    shell_args: string[];
    start_directory: string;
    font_family: string;
    font_size: number;
    scrollback: number;
  };
  network: { downloads: boolean; /** The address of the addon directory. Empty for none. */ directory: string };
}

export interface Layout {
  sidebar: { visible: boolean; width: number; position: Position; order: string[]; hidden: string[] };
  panels: Record<"terminal" | "shortcuts", { visible: boolean; size: number; position: Position }>;
  status_bar: {
    visible: boolean;
    position: "top" | "bottom";
    workspace: boolean;
    context: boolean;
    hints: boolean;
    terminal: boolean;
    tab: boolean;
  };
}

/** Open tabs and the layout around them. */
export interface Workspace {
  tabs: string[];
  active: number;
  layout: Layout;
}

export interface Keybinds {
  bindings: Record<string, string[]>;
}

export interface Limits {
  min: number;
  max: number;
}

export interface Problem {
  file: string;
  message: string;
}

export interface Theme {
  id: string;
  /** Whether it comes with MOTH and cannot be changed. */
  built_in: boolean;
  name: string;
  author: string;
  description: string;
  appearance: "dark" | "light";
  colors: Record<string, string>;
  typography: { font_families: string[]; line_height: number };
  /** The first four are null when they follow the theme's other colours. */
  terminal: Record<"background" | "foreground" | "cursor" | "selection", string | null> & Record<string, string | null>;
  components: { spacing: number; border_width: number; border_radius: number; focus_width: number };
}

export type Permission =
  | "notifications"
  | "clipboard.read"
  | "clipboard.write"
  | "files.list"
  | "audio.play"
  | "images.convert"
  | "mouse.click"
  | "programs.open"
  | "shortcuts.global";

/** A tab or a command. */
export interface Contribution {
  id: string;
  title: string;
}

export interface AddonTab extends Contribution {
  /** For a bar below every tab instead: the setting that shows it. */
  bar: string | null;
}

export interface AddonCommand extends Contribution {
  /** Whether its shortcut should also work in other programs, if the user allows it. */
  everywhere: boolean;
}

/** A shortcut that works in other programs. */
export interface GlobalShortcut {
  keys: string;
  addon: string;
  command: string;
}

export type AddonSetting = { key: string; label: string } & (
  | { type: "toggle"; default: boolean }
  | { type: "text"; default: string }
  | { type: "folder" }
  | { type: "number"; default: number; min: number; max: number }
  | { type: "choice"; default: string; options: { value: string; label: string }[] }
);

export interface Addon {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  permissions: Permission[];
  tabs: AddonTab[];
  commands: AddonCommand[];
  keybinds: { command: string; keys: string[] }[];
  settings: AddonSetting[];
  enabled: boolean;
  granted: Permission[];
  /** The address it was downloaded from. Empty if it was not. */
  source: string;
  values: Record<string, unknown>;
  /** Why it cannot run although it is enabled. */
  problem: string | null;
  signature: { state: "none" | "broken" } | { state: "valid"; key: string; official: boolean };
}

/** An addon in the directory. */
export interface Listing {
  id: string;
  name: string;
  author: string;
  description: string;
  version: string;
  permissions: Permission[];
  address: string;
  key: string;
}

export interface Directory {
  name: string;
  /** When it was downloaded, in seconds since 1970. */
  fetched: number;
  addons: Listing[];
  /** What is wrong with the entries that were left out. */
  problems: string[];
}

/** A path or git address, or an addon in the directory. */
export type AddonOrigin = { from: string } | { source: AddonSource; listed: string };

/** The MOTH project's own addons, or the directory that the user chose. */
export type AddonSource = "official" | "community";

export interface Item {
  id: string;
  title: string;
  detail: string;
  current: boolean;
}

/** Something to do with an item in a list. */
export interface MenuEntry {
  label: string;
  action: string;
  value: unknown;
}

/** One piece of an addon's tab. The backend has already checked it. */
export type Block =
  | { type: "heading"; text: string }
  | { type: "text"; text: string; tone: "normal" | "muted" | "danger" }
  | { type: "button"; label: string; action: string; focus: boolean }
  | { type: "input"; label: string; value: string; action: string; focus: boolean }
  | { type: "search"; label: string; value: string; action: string; enter: string }
  | {
      type: "slider";
      label: string;
      value: number;
      min: number;
      max: number;
      step: number;
      detail: string;
      action: string;
      /** The action for each change while it is being dragged. */
      live: string | null;
    }
  | { type: "checkbox"; label: string; checked: boolean; action: string }
  | { type: "choice"; label: string; value: string; options: { value: string; label: string }[]; action: string }
  | { type: "list"; label: string; items: Item[]; action: string; menu: MenuEntry[] }
  /** Never inside each other, and at most once in a tab. */
  | { type: "columns"; side: PlainBlock[]; main: PlainBlock[] };

export type PlainBlock = Exclude<Block, { type: "columns" }>;

export type AddonEvent = { addon: string } & (
  | { type: "view"; tab: string; blocks: Block[]; error: string | null }
  | { type: "open_tab"; tab: string }
  | { type: "open_setting"; key: string }
  | { type: "notice" | "error"; text: string }
  | { type: "failed"; reason: string }
);

export type InstallResult =
  | { result: "done"; id: string; addons: Addon[] }
  | {
      result: "exists";
      name: string;
      version: string;
      installed: string | null;
      /** Whether it is signed by whoever signed the installed copy. */
      author: "same" | "other" | "unknown";
    };

export type ImportResult = { result: "done"; id: string } | { result: "exists"; name: string };

/** What a change led to, and every theme there is now. */
export interface ThemeChange<Outcome> {
  outcome: Outcome;
  themes: Theme[];
}

export interface Config {
  settings: Settings;
  layout: Layout;
  keybinds: Keybinds;
  workspaces: Record<string, Workspace>;
  /** Empty for the default one. */
  profile: string;
  /** The others. */
  profiles: string[];
  font_size_limits: Limits;
  sidebar_width_limits: Limits;
  panel_size_limits: Limits;
  scrollback_limits: Limits;
  problems: Problem[];
}

export interface Startup {
  version: string;
  paths: { config: string; themes: string; addons: string; logs: string };
  config: Config;
  /** The first one is the default. */
  themes: Theme[];
  addons: Addon[];
  /** Where the official addons come from. Empty for nowhere yet. */
  official_address: string;
  /** Whether MOTH knows where to look for new versions of itself. */
  can_update: boolean;
  /** Null when not on Windows. */
  windows_build: number | null;
}

/** MOTH draws its own title bar, so it also has to do what the buttons there do. */
export const appWindow = {
  minimize: () => getCurrentWindow().minimize(),
  toggleMaximize: () => getCurrentWindow().toggleMaximize(),
  isMaximized: () => getCurrentWindow().isMaximized(),
};

/** Every backend call MOTH's interface makes goes through here. */
export const backend = {
  load: () => invoke<Startup>("config_load"),
  setSetting: (key: string, value: unknown) =>
    invoke<Settings>("config_set", { file: "settings", key, value }),
  setLayout: (key: string, value: unknown) =>
    invoke<Layout>("config_set", { file: "layout", key, value }),
  setKeybinds: (changes: KeyChanges) => invoke<Keybinds>("keybinds_set", { changes }),
  resetLayout: () => invoke<Layout>("layout_reset"),
  /** Saves the current layout with these tabs. */
  saveWorkspace: (name: string, tabs: string[], active: number) =>
    invoke<Config["workspaces"]>("workspace_save", { name, tabs, active }),
  openWorkspace: (name: string) => invoke<Layout>("workspace_open", { name }),
  removeWorkspace: (name: string) => invoke<Config["workspaces"]>("workspace_remove", { name }),
  /** Copies the current profile and switches to the copy. */
  createProfile: (name: string) => invoke<Config>("profile_create", { name }),
  switchProfile: (name: string) => invoke<Config>("profile_switch", { name }),
  removeProfile: (name: string) => invoke<string[]>("profile_remove", { name }),
  /** The outcome is the new theme's id. */
  copyTheme: (id: string) => invoke<ThemeChange<string>>("theme_copy", { id }),
  saveTheme: (theme: Theme) => invoke<ThemeChange<null>>("theme_save", { id: theme.id, theme }),
  removeTheme: (id: string) => invoke<ThemeChange<null>>("theme_remove", { id }),
  importTheme: (from: string, replace: boolean) => invoke<ThemeChange<ImportResult>>("theme_import", { from, replace }),
  /** Resolves with the path of the new file. */
  exportTheme: (id: string) => invoke<string>("theme_export", { id }),
  /** Starts the shell from the settings. `output` receives bytes, then the exit code. */
  terminalOpen: (cols: number, rows: number, output: Channel<ArrayBuffer | number>) =>
    invoke<{ id: number; shell: string }>("terminal_open", { cols, rows, output }),
  terminalWrite: (id: number, data: string) => invoke<void>("terminal_write", { id, data }),
  terminalResize: (id: number, cols: number, rows: number) => invoke<void>("terminal_resize", { id, cols, rows }),
  terminalAcknowledge: (id: number, bytes: number) => invoke<void>("terminal_acknowledge", { id, bytes }),
  terminalClose: (id: number) => invoke<void>("terminal_close", { id }),
  readClipboard: () => invoke<string>("clipboard_read"),
  writeClipboard: (text: string) => invoke<void>("clipboard_write", { text }),
  listenToAddons: (events: Channel<AddonEvent>) => invoke<void>("addons_listen", { events }),
  installAddon: (origin: AddonOrigin, replace: boolean) =>
    "listed" in origin
      ? invoke<InstallResult>("addon_install_listed", { source: origin.source, id: origin.listed, replace })
      : invoke<InstallResult>("addon_install", { from: origin.from, replace }),
  /** The directory as it was last downloaded, or null. Uses no network. */
  addonDirectory: (source: AddonSource) => invoke<Directory | null>("addon_directory", { source }),
  refreshAddonDirectory: (source: AddonSource) => invoke<Directory>("addon_directory_refresh", { source }),
  removeAddon: (id: string) => invoke<Addon[]>("addon_remove", { id }),
  setAddonEnabled: (id: string, enabled: boolean) => invoke<Addon[]>("addon_set_enabled", { id, enabled }),
  setAddonPermission: (id: string, permission: Permission, allowed: boolean) =>
    invoke<Addon[]>("addon_set_permission", { id, permission, allowed }),
  setAddonSetting: (id: string, key: string, value: unknown) =>
    invoke<Addon[]>("addon_set_setting", { id, key, value }),
  runAddonCommand: (id: string, command: string) => invoke<void>("addon_run_command", { id, command }),
  openAddonTab: (id: string, tab: string) => invoke<void>("addon_open_tab", { id, tab }),
  closeAddonTab: (id: string, tab: string) => invoke<void>("addon_close_tab", { id, tab }),
  actInAddonTab: (id: string, tab: string, action: string, value: unknown) =>
    invoke<void>("addon_act", { id, tab, action, value }),
  /** Makes these the only ones. Resolves with what went wrong with any of them. */
  setGlobalShortcuts: (wanted: GlobalShortcut[]) => invoke<string[]>("addons_set_shortcuts", { wanted }),
  /** The newer version, or null. */
  checkForUpdate: () => invoke<string | null>("update_check"),
  /** Closes MOTH if the result is "closing". */
  installUpdate: () =>
    invoke<{ result: "closing" | "restart" } | { result: "saved"; path: string }>("update_install"),
  quit: () => invoke<void>("quit"),
};
