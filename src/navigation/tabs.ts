import { startHistory, visit, type History } from "./history";

/** Open tabs, each with its own history. There is always at least one. */
export interface Tab {
  readonly id: number;
  readonly history: History;
}

export interface Tabs {
  readonly list: readonly Tab[];
  /** Position of the active tab in `list`. */
  readonly active: number;
  readonly nextId: number;
}

export const startTabs = (view: string, id = 1): Tabs => ({
  list: [{ id, history: startHistory(view) }],
  active: 0,
  nextId: id + 1,
});

/** New tabs for these views, leaving out those that no longer exist. */
export function arrangeTabs(
  views: readonly string[],
  active: number,
  nextId: number,
  exists: (view: string) => boolean,
  fallback: string,
): Tabs {
  const kept = views.filter(exists);
  if (kept.length === 0) return startTabs(fallback, nextId);
  // If the active one is gone, the next takes over, or the last.
  const at = Math.min(views.slice(0, active).filter(exists).length, kept.length - 1);
  const list = kept.map((view, i) => ({ id: nextId + i, history: startHistory(view) }));
  return { list, active: at, nextId: nextId + list.length };
}

export const activeTab = (tabs: Tabs): Tab => tabs.list[tabs.active]!;

/** Changes the active tab's history. */
export function changeHistory(tabs: Tabs, change: (history: History) => History): Tabs {
  const tab = activeTab(tabs);
  const history = change(tab.history);
  return history === tab.history ? tabs : { ...tabs, list: tabs.list.with(tabs.active, { ...tab, history }) };
}

export const visitInTab = (tabs: Tabs, view: string): Tabs => changeHistory(tabs, (history) => visit(history, view));

/** Opens a tab after the active one and switches to it. */
export function openTab(tabs: Tabs, view: string): Tabs {
  const active = tabs.active + 1;
  const tab: Tab = { id: tabs.nextId, history: startHistory(view) };
  return { list: tabs.list.toSpliced(active, 0, tab), active, nextId: tabs.nextId + 1 };
}

export function selectTab(tabs: Tabs, id: number): Tabs {
  const active = tabs.list.findIndex((tab) => tab.id === id);
  return active === -1 ? tabs : { ...tabs, active };
}

/** Closes a tab. The next one takes over, or the last. Closing the only tab opens `fallback`. */
export function closeTab(tabs: Tabs, id: number, fallback: string): Tabs {
  const at = tabs.list.findIndex((tab) => tab.id === id);
  if (at === -1) return tabs;
  if (tabs.list.length === 1) return startTabs(fallback, tabs.nextId);
  const list = tabs.list.toSpliced(at, 1);
  const active = at < tabs.active ? tabs.active - 1 : Math.min(tabs.active, list.length - 1);
  return { ...tabs, list, active };
}

/** Switches to a neighbouring tab, going round at the ends. */
export const stepTab = (tabs: Tabs, by: -1 | 1): Tabs => ({
  ...tabs,
  active: (tabs.active + by + tabs.list.length) % tabs.list.length,
});

/** Moves the active tab along the strip, stopping at the ends. */
export function moveTab(tabs: Tabs, by: -1 | 1): Tabs {
  const to = tabs.active + by;
  const other = tabs.list[to];
  if (!other) return tabs;
  return { ...tabs, list: tabs.list.with(to, activeTab(tabs)).with(tabs.active, other), active: to };
}
