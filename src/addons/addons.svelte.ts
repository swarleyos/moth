import { Channel } from "@tauri-apps/api/core";
import { tick } from "svelte";
import { SvelteMap } from "svelte/reactivity";

import { isAllowedForAddons, parseChord } from "../keybinds/chord";
import type { Action } from "../keybinds/keymap";
import { enterAddonTab } from "../navigation/focus";
import { navigation } from "../navigation/navigation.svelte";
import type { View } from "../navigation/views";
import { app } from "../stores/app.svelte";
import { backend, type Addon, type AddonEvent, type Block } from "../stores/backend";
import type { Field } from "../views/settings";

export interface TabContent {
  blocks: readonly Block[];
  error: string | null;
  /** Whether the addon has ended, so nothing in the tab works until it starts again. */
  ended: boolean;
}

export const settingId = (addon: string, key: string) => `addon.${addon}.${key}`;
export const commandId = (addon: string, command: string) => `addon.${addon}.${command}`;
export const viewId = (addon: string, tab: string) => `addon.${addon}.${tab}`;
const canRun = (addon: Addon) => addon.enabled && addon.problem === null;

/**
 * What the enabled addons add to MOTH. All of it comes from their manifests, so
 * no addon runs before the user opens its tab, runs its command or shows its bar.
 */
class Addons {
  /** The ones that are on and can run. */
  readonly active = $derived(app.addons.filter(canRun));
  readonly #content = new SvelteMap<string, TabContent>();
  /** How many places show each tab. While MOTH swaps views, that can be two. */
  readonly #shown = new Map<string, number>();
  #requests: Promise<unknown> = Promise.resolve();

  readonly views: readonly View[] = $derived(
    this.active.flatMap((addon) =>
      addon.tabs.filter((tab) => !tab.bar).map((tab) => ({
        id: viewId(addon.id, tab.id),
        title: tab.title,
        summary: `From the addon ${addon.name}`,
        defaultKeys: [],
        source: { addon, tab },
      })),
    ),
  );

  /** The bars that the user has turned on. */
  readonly bars = $derived(
    this.active.flatMap((addon) =>
      addon.tabs.filter((tab) => tab.bar && addon.values[tab.bar] === true).map((tab) => ({ addon, tab })),
    ),
  );

  readonly actions: readonly Action[] = $derived([
    ...this.views.map((view): Action => ({
      id: `view.${view.id}`,
      title: `Open ${view.title}`,
      context: "global",
      defaultKeys: [],
      run: () => navigation.open(view.id),
    })),
    ...this.active.flatMap((addon) =>
      addon.commands.map((command): Action => ({
        id: commandId(addon.id, command.id),
        title: `${addon.name}: ${command.title}`,
        context: "global",
        defaultKeys: (addon.keybinds.find((keybind) => keybind.command === command.id)?.keys ?? []).filter((key) =>
          isAllowedForAddons(parseChord(key) ?? ""),
        ),
        run: () => this.#request(() => backend.runAddonCommand(addon.id, command.id)),
      })),
    ),
  ]);

  readonly fields: readonly Field[] = $derived(this.active.flatMap(settingFields));

  listen() {
    const events = new Channel<AddonEvent>();
    events.onmessage = this.#receive;
    return backend.listenToAddons(events);
  }

  content(addon: string, tab: string): TabContent | undefined {
    return this.#content.get(viewId(addon, tab));
  }

  /** Keeps a tab up to date until the returned function is called. */
  showTab(addon: string, tab: string): () => void {
    const id = viewId(addon, tab);
    const count = (by: number) => {
      const now = (this.#shown.get(id) ?? 0) + by;
      this.#shown.set(id, now);
      return now;
    };
    if (count(1) === 1) this.openTab(addon, tab);
    return () => {
      count(-1);
      // The next view may show the same tab, and starts just after this one ends.
      queueMicrotask(() => {
        if (this.#shown.get(id) !== 0) return;
        this.#content.delete(id);
        this.#request(() => backend.closeAddonTab(addon, tab));
      });
    };
  }

  /** Also starts the addon again if it has ended. */
  openTab(addon: string, tab: string) {
    this.#request(() => backend.openAddonTab(addon, tab));
  }

  act(addon: string, tab: string, action: string, value: unknown = null) {
    this.#request(() => backend.actInAddonTab(addon, tab, action, value));
  }

  /** One at a time, so that quick presses arrive in order. */
  #request(send: () => Promise<void>) {
    this.#requests = this.#requests.then(send).catch((error: unknown) => app.notify("error", String(error)));
  }

  #receive = (event: AddonEvent) => {
    const addon = app.addons.find(({ id }) => id === event.addon);
    if (!addon) return;
    switch (event.type) {
      case "view": {
        const { blocks, error } = event;
        const id = viewId(addon.id, event.tab);
        if (this.#shown.get(id)) this.#content.set(id, { blocks, error, ended: false });
        break;
      }
      case "open_tab":
        navigation.open(viewId(addon.id, event.tab));
        // A tab that is already open does not draw its field again.
        void tick().then(enterAddonTab);
        break;
      case "open_setting":
        navigation.openSetting(settingId(addon.id, event.key));
        break;
      case "notice":
        app.notify("info", `${addon.name}: ${event.text}`);
        break;
      case "error":
        app.notify("error", `${addon.name}: ${event.text}`);
        break;
      case "failed":
        for (const tab of addon.tabs) {
          const id = viewId(addon.id, tab.id);
          if (this.#shown.get(id)) this.#content.set(id, { blocks: [], error: event.reason, ended: true });
        }
        app.notify("error", `${addon.name} has stopped: ${event.reason}`);
    }
  };
}

function settingFields(addon: Addon): Field[] {
  return addon.settings.map((setting): Field => {
    const base = {
      id: settingId(addon.id, setting.key),
      label: setting.label,
      // Says where it comes from, so an addon cannot pass for a part of MOTH.
      section: `Addon: ${addon.name}`,
      set: (value: unknown) => app.changeAddons(() => backend.setAddonSetting(addon.id, setting.key, value)),
    };
    const value = () => app.addons.find(({ id }) => id === addon.id)?.values[setting.key];
    switch (setting.type) {
      case "toggle":
        return { ...base, kind: "toggle", get: () => value() === true };
      case "number":
        return { ...base, kind: "number", limits: () => setting, step: 1, get: () => Number(value()) };
      case "choice":
        return { ...base, kind: "choice", options: () => setting.options, get: () => String(value()) };
      case "text":
        return { ...base, kind: "text", placeholder: "", get: () => String(value()) };
      case "folder":
        return {
          ...base,
          kind: "text",
          placeholder: "Full path of a folder",
          get: () => String(value()),
          // Windows' "Copy as path" adds quotes.
          set: (path) => base.set(path.trim().replace(/^"(.*)"$/, "$1")),
        };
    }
  });
}

export const addons = new Addons();
