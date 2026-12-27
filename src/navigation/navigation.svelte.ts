import { tick } from "svelte";

import { addons } from "../addons/addons.svelte";
import { commitField, focusField } from "./focus";
import { canStep, currentEntry, step } from "./history";
import {
  activeTab, arrangeTabs, changeHistory, closeTab, moveTab, openTab, selectTab, startTabs, stepTab, visitInTab, type Tabs,
} from "./tabs";
import { VIEWS, type View, type ViewId } from "./views";

const FIRST = VIEWS[0]!;

class Navigation {
  readonly #all: readonly View[] = $derived([...VIEWS, ...addons.views]);
  /** The views to list. Those that are part of another are reached from there. */
  readonly views = $derived(this.#all.filter((view) => !view.parent));
  #tabs = $state.raw<Tabs>(startTabs(FIRST.id));
  readonly #history = $derived(activeTab(this.#tabs).history);

  readonly tabs = $derived(
    this.#tabs.list.map((tab) => ({ id: tab.id, view: this.#find(currentEntry(tab.history)) ?? FIRST })),
  );
  readonly activeId = $derived(activeTab(this.#tabs).id);
  readonly position = $derived(this.#tabs.active + 1);
  readonly current: View = $derived(this.#find(currentEntry(this.#history)) ?? FIRST);
  /** The listed view that the user is in. */
  readonly place = $derived(this.current.parent ?? this.current.id);
  readonly canGoBack = $derived(canStep(this.#history, -1));
  readonly canGoForward = $derived(canStep(this.#history, 1));

  /** Sets the first view, with no history behind it. */
  start(id: string) {
    this.#tabs = startTabs(this.#find(id)?.id ?? FIRST.id);
  }

  /** Opens a view in the active tab. */
  open(id: string) {
    if (this.#find(id)) this.#change((tabs) => visitInTab(tabs, id));
  }

  /** Opens Settings, or another view, with this field focused. */
  openSetting(fieldId: string, view: ViewId = "settings") {
    this.open(view);
    void tick().then(() => focusField(fieldId));
  }

  /** The view in each tab, for `restore`. */
  get arrangement() {
    return { list: this.#tabs.list.map((tab) => currentEntry(tab.history)), active: this.#tabs.active };
  }

  /** Replaces every tab. Views that no longer exist are left out. */
  restore(views: readonly string[], active: number) {
    this.#change((tabs) => arrangeTabs(views, active, tabs.nextId, (id) => this.#find(id) !== undefined, FIRST.id));
  }

  openInNewTab(id: string) {
    if (this.#find(id)) this.#change((tabs) => openTab(tabs, id));
  }

  newTab = () => this.openInNewTab(FIRST.id);
  back = () => this.#change((tabs) => changeHistory(tabs, (history) => step(history, -1)));
  forward = () => this.#change((tabs) => changeHistory(tabs, (history) => step(history, 1)));
  selectTab = (id: number) => this.#change((tabs) => selectTab(tabs, id));
  stepTab = (by: -1 | 1) => this.#change((tabs) => stepTab(tabs, by));
  moveTab = (by: -1 | 1) => this.#change((tabs) => moveTab(tabs, by));
  closeTab = (id = this.activeId) => this.#change((tabs) => closeTab(tabs, id, FIRST.id));

  /** An addon's view is gone while the addon is off. Tabs that had it show the first view. */
  #find(id: string) {
    return this.#all.find((view) => view.id === id);
  }

  #change(change: (tabs: Tabs) => Tabs) {
    // The view is about to go away, and an unfinished edit with it.
    commitField();
    this.#tabs = change(this.#tabs);
  }
}

export const navigation = new Navigation();
