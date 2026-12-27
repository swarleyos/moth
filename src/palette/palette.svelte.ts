import { tick } from "svelte";

import { keyboard } from "../keybinds/keyboard.svelte";
import { customize, profileTitle } from "../customize/customize.svelte";
import type { Context } from "../keybinds/keymap";
import { navigation } from "../navigation/navigation.svelte";
import { app } from "../stores/app.svelte";
import { allFields, fieldElementId } from "../views/settings";
import { search } from "./match";

export interface Entry {
  id: string;
  title: string;
  hint: string;
  run: () => void;
}

class Palette {
  open = $state(false);
  /** Where focus was when the palette opened. It decides which actions make sense. */
  #contexts = $state.raw<readonly Context[]>([]);
  #query = $state("");
  #index = $state(0);

  readonly #entries: Entry[] = $derived([
    ...keyboard.actions.filter(
      ({ id, context }) => id !== "palette.open" && (context === "global" || this.#contexts.includes(context)),
    ).map(({ id, title, run }) => ({ id, title, hint: keyboard.hint(id), run })),
    ...navigation.tabs
      .filter((tab) => tab.id !== navigation.activeId)
      .map(({ id, view }) => ({
        id: `tab ${id}`,
        title: `Switch to tab: ${view.title}`,
        hint: "",
        run: () => navigation.selectTab(id),
      })),
    ...app.themes.map((theme) => ({
      id: `theme ${theme.id}`,
      title: `Theme: ${theme.name}`,
      hint: theme.id === app.theme.id ? "current" : "",
      run: () => void app.setSetting("interface.theme", theme.id),
    })),
    // With only one, there is nothing to switch to.
    ...(app.config.profiles.length > 0 ? ["", ...app.config.profiles] : []).map((name) => ({
      id: `profile ${name}`,
      title: `Profile: ${profileTitle(name)}`,
      hint: name === app.config.profile ? "current" : "",
      run: () => void customize.switchProfile(name),
    })),
    ...allFields().map((field) => ({
      id: `setting ${field.id}`,
      title: `Setting: ${field.label}`,
      hint: "",
      run: () => navigation.openSetting(fieldElementId(field)),
    })),
  ]);
  readonly results = $derived(search(this.#entries, this.#query, (entry) => entry.title));
  readonly selected = $derived(this.results[this.#index]);

  get query() {
    return this.#query;
  }
  set query(text: string) {
    this.#query = text;
    this.#index = 0;
  }

  show() {
    this.#contexts = keyboard.contexts;
    this.query = "";
    this.open = true;
  }

  close = () => {
    this.open = false;
  };

  move(by: -1 | 1) {
    const count = this.results.length;
    if (count > 0) this.#index = (this.#index + by + count) % count;
  }

  async run(entry = this.selected) {
    if (!entry) return;
    this.close();
    // Closing gives focus back, and some actions work on the focused item.
    await tick();
    entry.run();
  }
}

export const palette = new Palette();
