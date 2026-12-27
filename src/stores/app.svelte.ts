import type { KeyChanges } from "../keybinds/keymap";
import { panelInfo, type PanelId, type Position } from "../layouts/panels";
import { commitField } from "../navigation/focus";
import { backend, type Addon, type AddonOrigin, type Layout, type Limits, type Settings, type Startup, type Theme, type ThemeChange, type Config } from "./backend";

export interface Notice {
  kind: "info" | "error";
  text: string;
}

export interface PanelState {
  visible: boolean;
  size: number;
  position: Position;
  limits: Limits;
}

const NOTICE_MS = 4000;
const clamp = (value: number, { min, max }: Limits) =>
  Math.min(Math.max(Math.round(value), min), max);
const settle = (value: unknown): unknown => (typeof value === "function" ? value() : value);

/** Configuration as the interface sees it. The files on disk are the source of truth. */
class App {
  #startup = $state.raw<Startup>();
  #preview = $state.raw<Theme | null>(null);
  #saves: Promise<unknown> = Promise.resolve();
  #noticeTimer: ReturnType<typeof setTimeout> | undefined;

  /** Goes up each time the configuration is loaded. */
  loads = $state(0);
  notice = $state.raw<Notice | null>(null);

  get #loaded(): Startup {
    if (!this.#startup) throw new Error("Configuration was used before it was loaded");
    return this.#startup;
  }

  get version() {
    return this.#loaded.version;
  }
  get paths() {
    return this.#loaded.paths;
  }
  get config() {
    return this.#loaded.config;
  }

  get windowsBuild() {
    return this.#loaded.windows_build;
  }

  get addons() {
    return this.#loaded.addons;
  }

  /** Where the official addons come from. Empty for nowhere yet. */
  get officialAddress() {
    return this.#loaded.official_address;
  }

  get canUpdate() {
    return this.#loaded.can_update;
  }

  get themes() {
    return this.#loaded.themes;
  }
  /** The chosen theme, or the default if that one is missing or broken. */
  get theme() {
    const { theme } = this.config.settings.interface;
    if (this.#preview?.id === theme) return this.#preview;
    return this.themes.find(({ id }) => id === theme) ?? this.themes[0]!;
  }

  async load() {
    this.#startup = await backend.load();
    this.loads++;
  }

  reload = async () => {
    await this.#saves;
    try {
      await this.load();
      this.notify("info", "Configuration reloaded");
    } catch (error) {
      this.notify("error", `Could not reload: ${error}`);
    }
  };

  /**
   * Values that depend on the current one must be given as a function. It runs
   * when earlier saves are done, so quick repeated presses all count.
   */
  setSetting(key: string, value: unknown) {
    return this.#save(async () => this.#patch({ settings: await backend.setSetting(key, settle(value)) }));
  }

  setLayout(key: string, value: unknown) {
    return this.#save(async () => this.#patch({ layout: await backend.setLayout(key, settle(value)) }));
  }

  setKeybinds(changes: KeyChanges) {
    return this.#save(async () => this.#patch({ keybinds: await backend.setKeybinds(changes) }));
  }

  /** Workspaces and profiles change several files at once. Resolves with whether it worked. */
  async changeConfig(change: () => Promise<Partial<Config>>): Promise<boolean> {
    let done = false;
    await this.#save(async () => {
      this.#patch(await change());
      done = true;
    });
    return done;
  }

  /** Resolves with the outcome, or nothing if it failed. */
  async changeThemes<Outcome>(change: () => Promise<ThemeChange<Outcome>>): Promise<Outcome | undefined> {
    let result: Outcome | undefined;
    await this.#save(async () => {
      const { outcome, themes } = await change();
      this.setThemes(themes);
      result = outcome;
    });
    return result;
  }

  /** Shows a theme while a colour is being picked. `saveTheme` keeps it. */
  previewTheme(theme: Theme | null) {
    this.#preview = theme;
  }

  /** Resolves with whether it worked. */
  async saveTheme(theme: Theme): Promise<boolean> {
    this.#preview = theme;
    const saved = await this.changeThemes(() => backend.saveTheme(theme));
    // A newer change may be showing by now.
    if (this.#preview === theme) this.#preview = null;
    return saved !== undefined;
  }

  setThemes(themes: Theme[]) {
    this.#startup = { ...this.#loaded, themes };
  }

  /** Resolves with whether it worked. */
  async changeAddons(change: () => Promise<Addon[]>): Promise<boolean> {
    let done = false;
    await this.#save(async () => {
      this.#patchAddons(await change());
      done = true;
    });
    return done;
  }

  async installAddon(origin: AddonOrigin, replace: boolean) {
    const result = await backend.installAddon(origin, replace);
    if (result.result === "done") this.#patchAddons(result.addons);
    return result;
  }

  toggleStatusBar = () => this.setLayout("status_bar.visible", () => !this.config.layout.status_bar.visible);

  panel(id: PanelId): PanelState {
    const { layout, sidebar_width_limits, panel_size_limits } = this.config;
    if (id === "sidebar") return { ...layout.sidebar, size: layout.sidebar.width, limits: sidebar_width_limits };
    return { ...layout.panels[id], limits: panel_size_limits };
  }

  setPanel(id: PanelId, change: "visible" | "size" | "position", value: unknown) {
    const { key, sizeKey } = panelInfo(id);
    return this.setLayout(`${key}.${change === "size" ? sizeKey : change}`, value);
  }

  togglePanel(id: PanelId) {
    return this.setPanel(id, "visible", () => !this.panel(id).visible);
  }

  /** Moves a panel to the next place it can go. */
  movePanel(id: PanelId) {
    const { positions } = panelInfo(id);
    return this.setPanel(
      id,
      "position",
      () => positions[(positions.indexOf(this.panel(id).position) + 1) % positions.length],
    );
  }

  /** Shows a size while dragging. `savePanelSize` keeps it. */
  previewPanelSize(id: PanelId, wanted: number) {
    const { layout } = this.config;
    const size = clamp(wanted, this.panel(id).limits);
    this.#patch({
      layout:
        id === "sidebar"
          ? { ...layout, sidebar: { ...layout.sidebar, width: size } }
          : { ...layout, panels: { ...layout.panels, [id]: { ...layout.panels[id], size } } },
    });
  }

  savePanelSize(id: PanelId) {
    return this.setPanel(id, "size", this.panel(id).size);
  }

  resizePanel(id: PanelId, by: number) {
    return this.setPanel(id, "size", () => {
      const { size, limits } = this.panel(id);
      return clamp(size + by, limits);
    });
  }

  resizeFont(by: number) {
    return this.setSetting("interface.font_size", () => {
      const { settings, font_size_limits } = this.config;
      return clamp(settings.interface.font_size + by, font_size_limits);
    });
  }

  quit = async () => {
    commitField();
    await this.#saves;
    await backend.quit();
  };

  async copy(text: string, message = "Copied") {
    try {
      await backend.writeClipboard(text);
      this.notify("info", message);
    } catch (error) {
      this.notify("error", `Could not copy: ${error}`);
    }
  }

  async readClipboard(): Promise<string> {
    try {
      return await backend.readClipboard();
    } catch (error) {
      this.notify("error", `Could not paste: ${error}`);
      return "";
    }
  }

  notify(kind: Notice["kind"], text: string) {
    clearTimeout(this.#noticeTimer);
    this.notice = { kind, text };
    this.#noticeTimer = setTimeout(() => (this.notice = null), NOTICE_MS);
  }

  #patchAddons(addons: Addon[]) {
    this.#startup = { ...this.#loaded, addons };
  }

  #patch(change: Partial<Config>) {
    const loaded = this.#loaded;
    this.#startup = { ...loaded, config: { ...loaded.config, ...change } };
  }

  /** Runs saves one at a time, so the last change made is the last one written. */
  #save(write: () => Promise<void>) {
    const result = this.#saves
      .then(write)
      .catch((error: unknown) => this.notify("error", `Not saved: ${error}`));
    this.#saves = result;
    return result;
  }
}

export const app = new App();
