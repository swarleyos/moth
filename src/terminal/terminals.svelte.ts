import { tick } from "svelte";

import { focusRegion } from "../navigation/focus";
import { app } from "../stores/app.svelte";
import { Session } from "./session.svelte";

const hasFocus = () => document.activeElement?.closest("[data-region=terminal]") != null;

/** The open terminals. They keep running while the panel is hidden. */
class Terminals {
  list = $state.raw<readonly Session[]>([]);
  active = $state.raw<Session | null>(null);
  #nextKey = 1;

  /** Starts a terminal if there is none. Called when the panel appears. */
  ensureOne() {
    if (this.list.length === 0) this.#create();
  }

  /** Shows the panel, or moves to it, or hides it if it already has focus. */
  async toggle() {
    if (app.panel("terminal").visible && hasFocus()) await app.setPanel("terminal", "visible", false);
    else await this.show();
  }

  async show() {
    if (!app.panel("terminal").visible) await app.setPanel("terminal", "visible", true);
    await tick();
    focusRegion("terminal");
  }

  async create() {
    // An empty panel starts its first terminal by itself.
    if (app.panel("terminal").visible || this.list.length > 0) this.#create();
    await this.show();
  }

  select(session: Session) {
    this.active = session;
    void tick().then(() => session.focus());
  }

  step(by: -1 | 1) {
    const { length } = this.list;
    const next = this.list[(this.#activeIndex + by + length) % length];
    if (next) this.select(next);
  }

  close(session = this.active) {
    if (!session) return;
    const at = this.list.indexOf(session);
    if (at === -1) return;
    const focused = hasFocus();
    session.close();
    this.list = this.list.toSpliced(at, 1);
    if (session === this.active) this.active = this.list[at] ?? this.list.at(-1) ?? null;
    if (!this.active) void app.setPanel("terminal", "visible", false);
    else if (focused) this.select(this.active);
  }

  copy() {
    const text = this.active?.selection();
    if (text) void app.copy(text);
    else app.notify("info", "Select some terminal text first");
  }

  async paste() {
    const target = this.active;
    const text = await app.readClipboard();
    if (text) target?.paste(text);
  }

  get #activeIndex() {
    return this.active ? this.list.indexOf(this.active) : 0;
  }

  #create() {
    const session = new Session(this.#nextKey++, (finished) => this.close(finished));
    this.list = [...this.list, session];
    this.active = session;
  }
}

export const terminals = new Terminals();
