import { expect, it } from "vitest";

import { createKeymap, type Action, type Context } from "./keymap";

const action = (id: string, context: Context, ...defaultKeys: string[]): Action => ({
  id, context, defaultKeys, title: id, run: () => {},
});
const ACTIONS = [
  action("toggle", "global", "Ctrl+B"),
  action("quit", "global", "Ctrl+Q"),
  action("next", "navigation", "ArrowDown"),
  action("leave", "text", "Escape"),
  action("sidebar", "content", "Escape"),
];
const run = (map: ReturnType<typeof createKeymap>, contexts: Context | Context[], chord: string) =>
  map.resolve([contexts].flat(), chord)?.id;

it("tries the focused context, then global", () => {
  const map = createKeymap(ACTIONS, {});
  expect(run(map, "navigation", "ArrowDown")).toBe("next");
  expect(run(map, "content", "ArrowDown")).toBeUndefined();
  expect(run(map, "navigation", "Ctrl+B")).toBe("toggle");
  expect(run(map, "text", "Escape")).toBe("leave");
  expect(run(map, "content", "Escape")).toBe("sidebar");
  expect(map.conflicts).toEqual([]);
});

it("replaces, adds and removes shortcuts", () => {
  const map = createKeymap(ACTIONS, { next: ["j", "ArrowDown"], quit: [] });
  expect(run(map, "navigation", "J")).toBe("next");
  expect(run(map, "navigation", "ArrowDown")).toBe("next");
  expect(run(map, "global", "Ctrl+Q")).toBeUndefined();
});

it("never takes typing, even when a plain letter is bound globally", () => {
  const map = createKeymap(ACTIONS, { toggle: ["B"] });
  expect(run(map, "global", "B")).toBe("toggle");
  expect(run(map, "text", "B")).toBeUndefined();
});

it("reports conflicts and lets the user's binding win", () => {
  const map = createKeymap(ACTIONS, { quit: ["ctrl+b"] });
  expect(map.conflicts).toEqual([{ chord: "Ctrl+B", context: "global", winner: "quit", losers: ["toggle"] }]);
  expect(run(map, "global", "Ctrl+B")).toBe("quit");
  expect(map.activeKeys("quit")).toEqual(["Ctrl+B"]);
  expect(map.activeKeys("toggle")).toEqual([]);
});

it("reports unknown actions and invalid shortcuts", () => {
  const map = createKeymap(ACTIONS, { nope: ["A"], next: ["Banana"] });
  expect(map.problems).toHaveLength(2);
  expect(map.keys.get("next")).toEqual([]);
});

it("tries nested contexts from the inside out", () => {
  const map = createKeymap(ACTIONS, {});
  expect(run(map, ["navigation", "content"], "Escape")).toBe("sidebar");
  expect(run(map, ["text", "content"], "Escape")).toBe("leave");
  expect(run(createKeymap(ACTIONS, { sidebar: ["Enter"] }), ["text", "content"], "Enter")).toBeUndefined();
});

it("keeps outside shortcuts away from the palette and dialogs", () => {
  const map = createKeymap([...ACTIONS, action("pick", "palette", "Enter", "J", "Ctrl+J")], {});
  expect(run(map, "palette", "Enter")).toBe("pick");
  expect(run(map, "palette", "Ctrl+J")).toBe("pick");
  expect(run(map, "palette", "J")).toBeUndefined();
  expect(run(map, "palette", "Ctrl+B")).toBeUndefined();
  expect(run(map, "dialog", "Ctrl+Q")).toBeUndefined();
});

it("finds who already uses a shortcut", () => {
  const map = createKeymap(ACTIONS, {});
  expect(map.usersOf("Ctrl+B", "quit").sameContext.map(({ id }) => id)).toEqual(["toggle"]);
  expect(map.usersOf("Escape", "leave").otherContexts.map(({ id }) => id)).toEqual(["sidebar"]);
  expect(map.usersOf("Ctrl+B", "toggle").sameContext).toEqual([]);
});

it("leaves the terminal nearly every key", () => {
  const map = createKeymap(
    [
      ...ACTIONS,
      action("palette", "global", "Ctrl+Shift+P", "Ctrl+P"),
      { ...action("terminal", "global", "Ctrl+`"), inTerminal: true },
      action("copy", "terminal", "Ctrl+Shift+C"),
    ],
    {},
  );
  const inTerminal = (chord: string) => run(map, ["terminal", "panel"], chord);
  expect(inTerminal("Ctrl+Shift+C")).toBe("copy");
  expect(inTerminal("Ctrl+Shift+P")).toBe("palette");
  expect(inTerminal("Ctrl+`")).toBe("terminal");
  for (const chord of ["Ctrl+P", "Ctrl+B", "Ctrl+Q", "Escape", "ArrowDown", "Alt+ArrowLeft", "F6"]) {
    expect(inTerminal(chord), chord).toBeUndefined();
  }
});

it("says nothing about shortcuts for addons that are not there", () => {
  const map = createKeymap(ACTIONS, { "addon.gone.go": ["Ctrl+G"], "view.addon.gone.main": ["Ctrl+H"] });
  expect(map.problems).toEqual([]);
});

it("a search adds shortcuts to a text field without taking its own away", () => {
  const map = createKeymap(
    [action("results", "search", "ArrowDown", "J"), action("leave", "text", "Escape"), action("down", "navigation", "ArrowDown"), action("menu", "global", "M")],
    {},
  );
  const inSearch = (chord: string) => map.resolve(["search", "text", "content"], chord)?.id;
  expect(inSearch("ArrowDown")).toBe("results");
  expect(inSearch("Escape")).toBe("leave");
  expect(inSearch("J")).toBeUndefined();
  expect(inSearch("M")).toBeUndefined();
});
