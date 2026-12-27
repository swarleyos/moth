import { describe, expect, it } from "vitest";

import { chordFromEvent, isAllowedForAddons, isSafeWhileTyping, parseChord, type KeyInput } from "./chord";

const press = (key: string, code = "", held: Partial<KeyInput> = {}): KeyInput => ({
  key, code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...held,
});

describe("parseChord", () => {
  it.each([
    ["ctrl+shift+k", "Ctrl+Shift+K"],
    ["Shift + Ctrl + k", "Ctrl+Shift+K"],
    ["j", "J"],
    ["esc", "Escape"],
    ["Alt+Left", "Alt+ArrowLeft"],
    ["Ctrl+,", "Ctrl+,"],
    ["+", "+"],
    ["Ctrl++", "Ctrl++"],
    ["Ctrl+Plus", "Ctrl++"],
    ["Shift+?", "?"],
    ["f12", "F12"],
  ])("reads %s as %s", (text, expected) => expect(parseChord(text)).toBe(expected));

  it.each(["", "Ctrl", "Ctrl+", "Banana+K", "Ctrl+Banana", "K+Ctrl"])("rejects %j", (text) =>
    expect(parseChord(text)).toBeNull(),
  );
});

describe("chordFromEvent", () => {
  it("agrees with the written form", () => {
    expect(chordFromEvent(press("K", "KeyK", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+K");
    expect(chordFromEvent(press("+", "Equal", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl++");
    expect(chordFromEvent(press("?", "Slash", { shiftKey: true }))).toBe("?");
    expect(chordFromEvent(press(" ", "Space"))).toBe("Space");
    expect(chordFromEvent(press("Tab", "Tab", { shiftKey: true }))).toBe("Shift+Tab");
  });

  it("ignores lone modifiers and dead keys", () => {
    expect(chordFromEvent(press("Control", "ControlLeft", { ctrlKey: true }))).toBeNull();
    expect(chordFromEvent(press("Dead", "Quote"))).toBeNull();
  });

  it("uses the physical key where the layout types something else", () => {
    expect(chordFromEvent(press("&", "Digit1", { ctrlKey: true }))).toBe("Ctrl+1");
    expect(chordFromEvent(press("и", "KeyB", { ctrlKey: true }))).toBe("Ctrl+B");
  });

  it("treats AltGr as typing", () => {
    const altGr = { ctrlKey: true, altKey: true, getModifierState: (key: string) => key === "AltGraph" };
    expect(chordFromEvent(press("@", "KeyQ", altGr))).toBe("@");
  });
});

it("knows which shortcuts are safe while typing", () => {
  for (const chord of ["Ctrl+B", "Alt+ArrowLeft", "F6", "Shift+F6", "Escape"]) expect(isSafeWhileTyping(chord)).toBe(true);
  for (const chord of ["J", "Shift+J", "Enter", "ArrowDown", "Space", "+"]) expect(isSafeWhileTyping(chord)).toBe(false);
});

it("keeps addon defaults away from typing and editing", () => {
  for (const chord of ["Ctrl+Alt+A", "Alt+F9", "Ctrl+Shift+K"]) expect(isAllowedForAddons(chord), chord).toBe(true);
  for (const chord of ["", "A", "Shift+A", "Enter", "Escape", "F5", "Ctrl+V"]) {
    expect(isAllowedForAddons(chord), chord).toBe(false);
  }
});
