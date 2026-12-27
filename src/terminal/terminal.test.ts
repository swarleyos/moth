import { expect, it } from "vitest";

import type { Settings, Theme } from "../stores/backend";
import { shortTitle, terminalColors, terminalFont } from "./look";
import { createQueue } from "./queue";

const theme = {
  colors: { background: "#111", foreground: "#eee", accent: "#fa0", background_selected: "#333" },
  terminal: { background: null, foreground: "#fff", cursor: null, selection: null, red: "#f00", bright_red: "#f88" },
  typography: { font_families: ["Fira Code", "monospace"] },
} as unknown as Theme;
const settings = (terminal: string, ui: string) =>
  ({ terminal: { font_family: terminal }, interface: { font_family: ui } }) as Settings;

it("fills terminal colours in from the theme", () => {
  expect(terminalColors(theme)).toEqual({
    red: "#f00", brightRed: "#f88", background: "#111", foreground: "#fff", cursor: "#fa0", cursorAccent: "#111",
    selectionBackground: "#333",
  });
});

it("prefers the terminal's font, then the interface's", () => {
  expect(terminalFont(theme, settings("A", "B"))).toBe('"A", "Fira Code", monospace');
  expect(terminalFont(theme, settings("", "B"))).toBe('"B", "Fira Code", monospace');
  expect(terminalFont(theme, settings("", ""))).toBe('"Fira Code", monospace');
});

it("shortens program paths in titles, and nothing else", () => {
  expect(shortTitle("C:\\WINDOWS\\System32\\cmd.exe")).toBe("cmd");
  expect(shortTitle("me@host: ~/src")).toBe("me@host: ~/src");
});

it("sends input in order, holding it until ready and merging while busy", async () => {
  const sent: string[] = [];
  let release = () => {};
  const queue = createQueue<string>(
    (value) => {
      sent.push(value);
      return new Promise<void>((done) => (release = done));
    },
    (a, b) => a + b,
  );
  queue.push("a");
  queue.push("b");
  expect(sent).toEqual([]);
  queue.setReady(true);
  queue.push("c");
  queue.push("d");
  expect(sent).toEqual(["ab"]);
  release();
  await new Promise((done) => setTimeout(done));
  expect(sent).toEqual(["ab", "cd"]);
});

it("carries on after a failed send", async () => {
  const sent: number[] = [];
  const queue = createQueue<number>(
    async (value) => {
      sent.push(value);
      throw new Error("gone");
    },
    (_, next) => next,
  );
  queue.setReady(true);
  queue.push(1);
  await new Promise((done) => setTimeout(done));
  queue.push(2);
  expect(sent).toEqual([1, 2]);
});
