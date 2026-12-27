import { expect, it } from "vitest";

import { currentEntry, step } from "./history";
import { activeTab, changeHistory, closeTab, moveTab, openTab, selectTab, startTabs, stepTab, visitInTab, type Tabs } from "./tabs";

const views = (tabs: Tabs) => tabs.list.map((tab) => currentEntry(tab.history)).join("");
const shown = (tabs: Tabs) => currentEntry(activeTab(tabs).history);
const abc = () => openTab(openTab(startTabs("a"), "b"), "c");

it("opens tabs after the active one", () => {
  const tabs = openTab(selectTab(abc(), 1), "x");
  expect(views(tabs)).toBe("axbc");
  expect(shown(tabs)).toBe("x");
  expect(new Set(tabs.list.map((tab) => tab.id)).size).toBe(4);
});

it("keeps a separate history for each tab", () => {
  let tabs = visitInTab(startTabs("a"), "b");
  tabs = visitInTab(openTab(tabs, "c"), "d");
  tabs = changeHistory(tabs, (history) => step(history, -1));
  expect(shown(tabs)).toBe("c");
  tabs = changeHistory(stepTab(tabs, -1), (history) => step(history, -1));
  expect(views(tabs)).toBe("ac");
});

it("picks a sensible tab after closing", () => {
  expect(shown(closeTab(selectTab(abc(), 2), 2, "z"))).toBe("c");
  expect(shown(closeTab(abc(), 3, "z"))).toBe("b");
  expect(shown(closeTab(abc(), 1, "z"))).toBe("c");
  expect(closeTab(abc(), 99, "z").list).toHaveLength(3);
});

it("always leaves one tab, and never reuses an ID", () => {
  const tabs = closeTab(startTabs("a"), 1, "home");
  expect(views(tabs)).toBe("home");
  expect(activeTab(tabs).id).toBe(2);
});

it("goes round when switching and stops at the ends when moving", () => {
  expect(shown(stepTab(abc(), 1))).toBe("a");
  expect(views(moveTab(abc(), -1))).toBe("acb");
  expect(shown(moveTab(abc(), -1))).toBe("c");
  expect(moveTab(abc(), 1)).toEqual(abc());
});
