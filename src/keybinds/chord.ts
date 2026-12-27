/**
 * Shortcuts as text, such as "Ctrl+Shift+K".
 *
 * Letters keep Shift ("Shift+K"). Symbols are named by the character they
 * produce, without Shift ("?" rather than "Shift+/"), so they mean the same
 * thing on every keyboard layout.
 */

const MODIFIERS = ["Ctrl", "Alt", "Shift", "Meta"] as const;
type Modifier = (typeof MODIFIERS)[number];

const MODIFIER_ALIASES: Record<string, Modifier> = {
  ctrl: "Ctrl",
  control: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  meta: "Meta",
  super: "Meta",
  win: "Meta",
};

const NAMED_KEYS = [
  "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowUp", "Backspace", "Delete", "End", "Enter",
  "Escape", "Home", "Insert", "PageDown", "PageUp", "Space", "Tab",
  ...Array.from({ length: 24 }, (_, i) => `F${i + 1}`),
];

const KEY_ALIASES = new Map<string, string>([
  ...NAMED_KEYS.map((key): [string, string] => [key.toLowerCase(), key]),
  ["down", "ArrowDown"],
  ["left", "ArrowLeft"],
  ["right", "ArrowRight"],
  ["up", "ArrowUp"],
  ["esc", "Escape"],
  ["return", "Enter"],
  ["plus", "+"],
]);

export type KeyInput = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey"> & {
  getModifierState?: (key: string) => boolean;
};

const isLetter = (key: string) => /^[a-z]$/i.test(key);
const isCharacter = (key: string) => [...key].length === 1;

function build(modifiers: ReadonlySet<Modifier>, key: string): string {
  const kept = MODIFIERS.filter(
    (modifier) => modifiers.has(modifier) && !(modifier === "Shift" && isCharacter(key) && !isLetter(key)),
  );
  return [...kept, isLetter(key) ? key.toUpperCase() : key].join("+");
}

/** Returns the standard spelling of a shortcut, or null if it is not valid. */
export function parseChord(text: string): string | null {
  const trimmed = text.trim();
  // "+" separates parts and is also a key: "+", "Ctrl++".
  const plusKey = trimmed === "+" || trimmed.endsWith("++");
  const parts = (plusKey ? trimmed.slice(0, -1) : trimmed).split("+").map((part) => part.trim());
  if (plusKey) {
    parts.pop();
    if (parts.length > 0 && parts.at(-1) === "") parts.pop();
    parts.push("+");
  }

  const name = parts.pop();
  if (!name) return null;
  const key = KEY_ALIASES.get(name.toLowerCase()) ?? (isCharacter(name) ? name : null);
  if (!key) return null;

  const modifiers = new Set<Modifier>();
  for (const part of parts) {
    const modifier = MODIFIER_ALIASES[part.toLowerCase()];
    if (!modifier) return null;
    modifiers.add(modifier);
  }
  return build(modifiers, key);
}

/** Returns the shortcut a key press stands for, or null for a lone modifier. */
export function chordFromEvent(event: KeyInput): string | null {
  // AltGr reports itself as Ctrl+Alt, but the user is typing a character.
  const altGraph = event.getModifierState?.("AltGraph") ?? false;
  const modifiers = new Set<Modifier>();
  if (event.ctrlKey && !altGraph) modifiers.add("Ctrl");
  if (event.altKey && !altGraph) modifiers.add("Alt");
  if (event.shiftKey) modifiers.add("Shift");
  if (event.metaKey) modifiers.add("Meta");

  let key = event.key === " " ? "Space" : event.key;
  // On layouts where ` is an accent key, Ctrl+` would otherwise have no name.
  if (key === "Dead" && event.code === "Backquote" && event.ctrlKey && !altGraph) key = "`";
  if (modifiers.has("Ctrl") || modifiers.has("Alt")) {
    // Ctrl+1 and Ctrl+B must work where those keys type something else,
    // such as AZERTY digits or a Cyrillic layout.
    const digit = /^Digit(\d)$/.exec(event.code)?.[1];
    const letter = /^Key([A-Z])$/.exec(event.code)?.[1];
    if (digit && !event.shiftKey) key = digit;
    else if (letter && isCharacter(key) && key.charCodeAt(0) > 127) key = letter;
  }

  const known = KEY_ALIASES.get(key.toLowerCase()) ?? (isCharacter(key) ? key : null);
  return known && build(modifiers, known);
}

/** True for shortcuts that terminal programs cannot receive, so taking them costs nothing. */
export const isSafeInTerminal = (chord: string): boolean => /^(Ctrl\+(Alt\+)?Shift|(\w+\+)*Meta)\+/.test(chord);

/** True for shortcuts that type a character. */
export const isTyping = (chord: string): boolean => /^(Shift\+)?(.|Space)$/u.test(chord);

/** True for shortcuts that cannot be ordinary typing or text editing. */
export function isSafeWhileTyping(chord: string): boolean {
  return /^(Ctrl|Alt|Meta)\+/.test(chord) || /^(Shift\+)?(F\d+|Escape)$/.test(chord);
}

const EDITING_KEYS = new Set(["Ctrl+A", "Ctrl+C", "Ctrl+V", "Ctrl+X", "Ctrl+Y", "Ctrl+Z", "Ctrl+Shift+Z"]);

/** Whether an addon may have this as a default. It must not get in the way of typing, editing or moving around. */
export const isAllowedForAddons = (chord: string): boolean =>
  /^(Ctrl|Alt|Meta)\+/.test(chord) && !EDITING_KEYS.has(chord);
