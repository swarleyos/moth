import { addons } from "../addons/addons.svelte";
import { customize } from "../customize/customize.svelte";
import { app } from "../stores/app.svelte";
import { ACTIONS } from "./actions";
import { chordFromEvent, parseChord } from "./chord";
import { contextsOf } from "./context";
import { createKeymap, type Action, type Context, type KeyChanges } from "./keymap";

/** Web page shortcuts, such as reload and print, that make no sense in MOTH. */
const BROWSER_KEYS = new Set([
  "F3", "F5", "F7", "Shift+F5", "Ctrl+F5", "Ctrl+F", "Ctrl+G", "Ctrl+J", "Ctrl+P", "Ctrl+R", "Ctrl+Shift+R",
  "Ctrl+S", "Ctrl+U",
]);

class Keyboard {
  /** MOTH's own come first, so an addon's default shortcut never replaces one of them. */
  readonly actions: readonly Action[] = $derived([...ACTIONS, ...customize.actions, ...addons.actions]);
  readonly keymap = $derived(createKeymap(this.actions, app.config.keybinds.bindings));
  /** The contexts around the focused element, innermost first. */
  contexts = $state.raw<readonly Context[]>([]);
  readonly context: Context = $derived(this.contexts[0] ?? "global");
  /** The region that last had focus, so it can be given back. */
  region = "sidebar";
  /** The same, leaving out the terminal, to go back to from there. */
  homeRegion = "sidebar";
  /** Whether the next key press is wanted as a shortcut. */
  recording = $state(false);
  #recorder: ((chord: string | null) => void) | null = null;

  /** The first working shortcut for an action, for hints. Empty when it has none. */
  hint(actionId: string): string {
    return this.keymap.activeKeys(actionId)[0] ?? "";
  }

  isChanged(actionId: string): boolean {
    return app.config.keybinds.bindings[actionId] !== undefined;
  }

  /** Saves shortcuts. An action set to its defaults is no longer listed as changed. */
  setKeys(changes: KeyChanges) {
    const minimal: KeyChanges = {};
    for (const [id, chords] of Object.entries(changes)) {
      const defaults = this.actions.find((action) => action.id === id)?.defaultKeys.map(parseChord) ?? [];
      const same = chords?.length === defaults.length && chords.every((chord, i) => chord === defaults[i]);
      minimal[id] = same ? null : chords;
    }
    return app.setKeybinds(minimal);
  }

  /** Whether MOTH has a use for a key press where focus is now. */
  claims(event: KeyboardEvent): boolean {
    const chord = chordFromEvent(event);
    return chord !== null && this.keymap.resolve(contextsOf(document.activeElement), chord) !== null;
  }

  /** Resolves with the next shortcut pressed, or null if Escape or a cancel came first. */
  record(): Promise<string | null> {
    this.cancelRecording();
    return new Promise((done) => {
      this.#recorder = done;
      this.recording = true;
    });
  }

  cancelRecording() {
    this.#finishRecording(null);
  }

  #finishRecording(chord: string | null) {
    this.#recorder?.(chord);
    this.#recorder = null;
    this.recording = false;
  }

  handleKeydown = (event: KeyboardEvent) => {
    // During IME composition, keys belong to the input method.
    if (event.defaultPrevented || event.isComposing) return;
    const chord = chordFromEvent(event);

    if (this.#recorder) {
      event.preventDefault();
      // The key that started the recording may still be held down.
      if (!chord || event.repeat) return;
      this.#finishRecording(chord === "Escape" ? null : chord);
      return;
    }

    if (!chord) return;
    const action = this.keymap.resolve(contextsOf(document.activeElement), chord);
    if (action) {
      event.preventDefault();
      if (!event.repeat || action.repeats) action.run();
      return;
    }
    const heldEnter = event.repeat && chord === "Enter" && event.target instanceof HTMLButtonElement;
    if (heldEnter || (import.meta.env.PROD && BROWSER_KEYS.has(chord))) event.preventDefault();
  };

  updateContext = () => {
    this.contexts = contextsOf(document.activeElement);
    const region = document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset.region;
    if (region) this.region = region;
    if (region && region !== "terminal") this.homeRegion = region;
  };
}

export const keyboard = new Keyboard();
