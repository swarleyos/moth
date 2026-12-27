import { tick } from "svelte";

import type { Action } from "../keybinds/keymap";
import { commitField } from "../navigation/focus";
import { navigation } from "../navigation/navigation.svelte";
import type { View } from "../navigation/views";
import { app } from "../stores/app.svelte";
import { backend } from "../stores/backend";
import { placeBefore } from "./order";

/** What `general.start_view` holds to start with a workspace. */
export const WORKSPACE_PREFIX = "workspace:";

class Customize {
  /** Whether the theme editor is open. */
  editingTheme = $state(false);
  #workspace = $state("");

  /** The workspace that was opened or saved last, if it still exists. */
  readonly workspace = $derived(Object.hasOwn(app.config.workspaces, this.#workspace) ? this.#workspace : "");

  /** One for each workspace, so that they can have shortcuts. */
  readonly actions: readonly Action[] = $derived(
    Object.keys(app.config.workspaces).map((name) => ({
      id: `workspace.open.${name}`,
      title: `Workspace: ${name}`,
      context: "global",
      defaultKeys: [],
      run: () => void this.openWorkspace(name),
    })),
  );

  async openWorkspace(name: string) {
    commitField();
    const saved = app.config.workspaces[name];
    if (!saved) return;
    if (!(await app.changeConfig(async () => ({ layout: await backend.openWorkspace(name) })))) return;
    navigation.restore(saved.tabs, saved.active);
    this.#workspace = name;
  }

  /** Saves the open tabs and the layout, over an older workspace of that name. */
  async saveWorkspace(name: string) {
    const { list, active } = navigation.arrangement;
    const done = await app.changeConfig(async () => ({ workspaces: await backend.saveWorkspace(name, list, active) }));
    if (done) {
      this.#workspace = name;
      app.notify("info", `Saved the workspace ${name}`);
    }
    return done;
  }

  /** Saves over the current workspace, or goes to where one can be made. */
  updateWorkspace() {
    if (this.workspace) return void this.saveWorkspace(this.workspace);
    navigation.openSetting("new-workspace", "customize");
  }

  /** Moves a view in the sidebar to just before another one, or to the end. */
  placeView(id: string, before: string | null) {
    return this.#arrange((ids) => placeBefore(ids, id, before));
  }

  /** Moves a view past its neighbour in the sidebar, or in the list of all views, which has hidden ones too. */
  stepView(id: string, by: -1 | 1, withHidden = false) {
    return this.#arrange((ids) => {
      const { hidden } = app.config.layout.sidebar;
      const listed = withHidden ? ids : ids.filter((other) => !hidden.includes(other));
      const at = listed.indexOf(id);
      if (at === -1 || listed[at + by] === undefined) return ids;
      return placeBefore(ids, id, listed[by === 1 ? at + 2 : at - 1] ?? null);
    });
  }

  /** Moves the focused view, in the sidebar or in the list of its views, and keeps focus on it. */
  async stepFocusedView(by: -1 | 1) {
    const focused = document.activeElement;
    if (!(focused instanceof HTMLElement)) return;
    const inSidebar = focused.closest("nav") !== null;
    const id = inSidebar ? focused.dataset.view : focused.closest("#layout") ? focused.dataset.row : undefined;
    if (id === undefined) return;
    await this.stepView(id, by, !inSidebar);
    await tick();
    if (document.activeElement === document.body || document.activeElement?.contains(focused)) focused.focus();
    focused.scrollIntoView({ block: "nearest" });
  }

  #arrange(change: (ids: string[]) => string[]) {
    return app.setLayout("sidebar.order", () => {
      const { order } = app.config.layout.sidebar;
      const ids = inOrder(navigation.views, order).map((view) => view.id);
      // Tabs of addons that are off keep a place for when they return.
      return [...change(ids), ...order.filter((id) => !ids.includes(id))];
    });
  }

  /** Puts the sidebar, panels and status bar back as they were at first. */
  resetLayout = async () => {
    const done = await app.changeConfig(async () => ({ layout: await backend.resetLayout() }));
    if (done) app.notify("info", "The layout is back to its defaults");
  };

  removeWorkspace = (name: string) =>
    app.changeConfig(async () => ({ workspaces: await backend.removeWorkspace(name) }));

  async switchProfile(name: string) {
    commitField();
    if (name === app.config.profile) return;
    if (!(await app.changeConfig(() => backend.switchProfile(name)))) return;
    this.#workspace = "";
    app.notify("info", `Using the profile ${profileTitle(name)}`);
  }

  createProfile = (name: string) => app.changeConfig(() => backend.createProfile(name));

  removeProfile = (name: string) =>
    app.changeConfig(async () => ({ profiles: await backend.removeProfile(name) }));

  /** Edits a theme. MOTH's own stay as they are, so those are copied first. */
  async editTheme(id = app.theme.id) {
    const theme = app.themes.find((one) => one.id === id);
    if (!theme) return;
    const own = theme.built_in ? await app.changeThemes(() => backend.copyTheme(id)) : id;
    if (own === undefined) return;
    await app.setSetting("interface.theme", own);
    this.editingTheme = true;
    navigation.openSetting("theme-name", "customize");
  }
}

export const customize = new Customize();

export const profileTitle = (name: string) => name || "Default";

/** The sidebar's views in the user's order. New ones come after those the user has placed. */
export function inOrder(views: readonly View[], order: readonly string[]): View[] {
  const place = ({ id }: View) => (order.includes(id) ? order.indexOf(id) : Infinity);
  return views.toSorted((a, b) => (place(a) === place(b) ? 0 : place(a) - place(b)));
}
