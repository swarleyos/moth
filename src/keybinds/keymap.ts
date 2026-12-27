import { isSafeInTerminal, isSafeWhileTyping, isTyping, parseChord } from "./chord";

/** Where a shortcut applies. See docs/configuration.md. */
export type Context = "global" | "navigation" | "content" | "panel" | "text" | "terminal" | "palette" | "dialog" | "search";

/** Typing in these never triggers a shortcut. */
const TYPING: ReadonlySet<Context> = new Set<Context>(["text", "search", "palette", "terminal"]);
/** While one of these is open, shortcuts from outside it do nothing. */
const MODAL: ReadonlySet<Context> = new Set<Context>(["palette", "dialog"]);

export interface Action {
  /** Stable name used in keybinds.toml. */
  id: string;
  title: string;
  context: Context;
  defaultKeys: readonly string[];
  /** Whether holding the keys down runs it again and again. */
  repeats?: boolean;
  /** Whether a global action's shortcuts work in the terminal, whatever they are. */
  inTerminal?: boolean;
  run: () => void;
}

export type Overrides = Readonly<Record<string, readonly string[]>>;
/** New shortcuts by action ID. `null` returns an action to its defaults. */
export type KeyChanges = Record<string, readonly string[] | null>;

export interface Conflict {
  chord: string;
  context: Context;
  /** The action that runs. */
  winner: string;
  losers: string[];
}

export interface Keymap {
  /** Shortcuts assigned to each action, in the user's order. */
  keys: ReadonlyMap<string, readonly string[]>;
  /** The assigned shortcuts that really run the action, leaving out lost conflicts. */
  activeKeys: (actionId: string) => readonly string[];
  conflicts: readonly Conflict[];
  /** Problems with the user's overrides. */
  problems: readonly string[];
  /** Finds the action for a shortcut. `contexts` runs from the innermost out. */
  resolve: (contexts: readonly Context[], chord: string) => Action | null;
  /** Other actions that already have a shortcut, split by whether they collide with `actionId`. */
  usersOf: (chord: string, actionId: string) => { sameContext: Action[]; otherContexts: Action[] };
}

export function createKeymap(actions: readonly Action[], overrides: Overrides): Keymap {
  const byId = new Map(actions.map((action) => [action.id, action]));
  const problems = Object.keys(overrides)
    // Shortcuts for an addon that is off or a deleted workspace wait for its return.
    .filter((id) => !byId.has(id) && !/^((view\.)?addon|workspace\.open)\./.test(id))
    .map((id) => `There is no action called "${id}".`);

  const keys = new Map<string, readonly string[]>();
  for (const action of actions) {
    const chords = new Set<string>();
    for (const text of overrides[action.id] ?? action.defaultKeys) {
      const chord = parseChord(text);
      if (chord) chords.add(chord);
      else problems.push(`"${text}" is not a valid shortcut for "${action.id}".`);
    }
    keys.set(action.id, [...chords]);
  }

  // The user's own bindings come first, so they beat defaults they collide with.
  const byPriority = [
    ...actions.filter((action) => overrides[action.id]),
    ...actions.filter((action) => !overrides[action.id]),
  ];
  const slot = (context: Context, chord: string) => `${context} ${chord}`;
  const bound = new Map<string, Action>();
  const conflicts = new Map<string, Conflict>();
  for (const action of byPriority) {
    for (const chord of keys.get(action.id) ?? []) {
      const name = slot(action.context, chord);
      const winner = bound.get(name);
      if (!winner) {
        bound.set(name, action);
        continue;
      }
      const conflict = conflicts.get(name) ?? { chord, context: action.context, winner: winner.id, losers: [] };
      conflict.losers.push(action.id);
      conflicts.set(name, conflict);
    }
  }

  return {
    keys,
    activeKeys(actionId) {
      const action = byId.get(actionId);
      if (!action) return [];
      return (keys.get(actionId) ?? []).filter((chord) => bound.get(slot(action.context, chord)) === action);
    },
    conflicts: [...conflicts.values()],
    problems,
    resolve(contexts, chord) {
      let typing = false;
      for (const context of contexts) {
        if (TYPING.has(context) && isTyping(chord)) return null;
        if (!typing || isSafeWhileTyping(chord)) {
          const action = bound.get(slot(context, chord));
          if (action) return action;
        }
        if (MODAL.has(context)) return null;
        // Programs in the terminal need nearly every key, so few others get past it.
        if (context === "terminal") {
          const action = bound.get(slot("global", chord));
          return action && (action.inTerminal || isSafeInTerminal(chord)) ? action : null;
        }
        // "text" comes right after "search", for the same field.
        typing ||= TYPING.has(context) && context !== "search";
      }
      if (typing && !isSafeWhileTyping(chord)) return null;
      return bound.get(slot("global", chord)) ?? null;
    },
    usersOf(chord, actionId) {
      const context = byId.get(actionId)?.context;
      const others = actions.filter(({ id }) => id !== actionId && keys.get(id)?.includes(chord));
      return {
        sameContext: others.filter((other) => other.context === context),
        otherContexts: others.filter((other) => other.context !== context),
      };
    },
  };
}
