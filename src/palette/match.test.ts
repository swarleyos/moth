import { expect, it } from "vitest";

import { search } from "./match";

const ITEMS = ["Open Settings", "Toggle sidebar", "Toggle status bar", "Setting: Font size", "Quit MOTH"];
const find = (query: string) => search(ITEMS, query, (item) => item);

it("keeps everything, in order, for an empty query", () => expect(find("  ")).toEqual(ITEMS));

it("ranks whole matches above scattered letters", () => {
  expect(find("setting")[0]).toBe("Setting: Font size");
  expect(find("quit")).toEqual(["Quit MOTH"]);
  expect(find("bar")[0]).toMatch(/bar$/);
});

it("matches initials and words in any order", () => {
  expect(find("tsb")).toContain("Toggle status bar");
  expect(find("size font")).toEqual(["Setting: Font size"]);
});

it("returns nothing when a letter is missing", () => expect(find("zzz")).toEqual([]));
