import { expect, it } from "vitest";

import { arrangeTabs, activeTab } from "../navigation/tabs";
import { currentEntry } from "../navigation/history";
import { contrast, splitColor } from "./colors";
import { placeBefore } from "./order";

it("splits colours of every length", () => {
  expect(splitColor("#Fa0")).toEqual({ solid: "#ffaa00", alpha: "" });
  expect(splitColor("#11223344")).toEqual({ solid: "#112233", alpha: "44" });
});

it("moves an item before another, or to the end", () => {
  const ids = ["a", "b", "c"];
  expect(placeBefore(ids, "c", "a")).toEqual(["c", "a", "b"]);
  expect(placeBefore(ids, "a", "c")).toEqual(["b", "a", "c"]);
  expect(placeBefore(ids, "a", null)).toEqual(["b", "c", "a"]);
  expect(placeBefore(ids, "b", "b")).toEqual(ids);
});

it("measures contrast", () => {
  expect(contrast("#000", "#ffffff")).toBeCloseTo(21);
  expect(contrast("#777777", "#777777")).toBe(1);
});

it("restores tabs, and keeps the right one active when some are gone", () => {
  const exists = (id: string) => id !== "gone";
  const views = (list: readonly string[], active: number) => {
    const tabs = arrangeTabs(list, active, 5, exists, "home");
    return [tabs.list.map((tab) => currentEntry(tab.history)), currentEntry(activeTab(tabs).history), tabs.list[0]!.id];
  };
  expect(views(["a", "gone", "b"], 2)).toEqual([["a", "b"], "b", 5]);
  expect(views(["a", "gone", "b"], 1)).toEqual([["a", "b"], "b", 5]);
  expect(views(["a", "gone"], 1)).toEqual([["a"], "a", 5]);
  expect(views(["gone"], 0)).toEqual([["home"], "home", 5]);
});
