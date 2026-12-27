/** Keyboard focus between regions (sidebar, content, panels) and within lists. */

// Menu buttons and toggles belong to the item beside them.
const FOCUSABLE = "button:not(:disabled, [data-menu]), input:not([data-beside]), select, textarea, [tabindex='0']";

const regions = () => [...document.querySelectorAll<HTMLElement>("[data-region]")];

function enter(region: HTMLElement) {
  const current = region.querySelector<HTMLElement>("[aria-current=page]");
  (current ?? region).focus();
}

/** Returns false if there is no such region on screen. */
export function focusRegion(name: string): boolean {
  const region = regions().find((element) => element.dataset.region === name);
  if (region) enter(region);
  return region !== undefined;
}

export function cycleRegion(by: -1 | 1) {
  const all = regions();
  if (all.length === 0) return;
  const at = all.findIndex((region) => region.contains(document.activeElement));
  const next = at === -1 ? 0 : (at + by + all.length) % all.length;
  enter(all[next]!);
}

/** Moves within the focused list: by one item, or to either end. */
export function moveInList(to: -1 | 1 | "first" | "last") {
  const list = document.activeElement?.closest("[data-list]");
  if (!list) return;
  const items = [...list.querySelectorAll<HTMLElement>(FOCUSABLE)];
  const beside = document.activeElement?.closest("[data-beside]")?.closest("li");
  const at = items.findIndex((item) => item === document.activeElement || beside?.contains(item));
  const index = to === "first" ? 0 : to === "last" ? items.length - 1 : at + to;
  items[Math.min(Math.max(index, 0), items.length - 1)]?.focus();
}

/**
 * Moves into an addon's tab, to the block it wants to start at. If that is not
 * on screen yet, it takes over from the tab when it appears.
 */
export function enterAddonTab() {
  const wanted = document.querySelector<HTMLElement>("main [data-focus]");
  if (wanted) wanted.focus();
  else focusRegion("content");
  if (wanted instanceof HTMLInputElement) wanted.select();
}

/** Moves to a field, opening the sections around it. */
export function focusField(id: string) {
  const field = document.getElementById(id);
  let section = field?.closest("details");
  while (section) {
    section.open = true;
    section = section.parentElement?.closest("details");
  }
  field?.focus();
}

/** From a search field to the first item of the results below it. */
export function focusResults() {
  const field = document.activeElement;
  const items = [...document.querySelectorAll<HTMLElement>("main [data-item][tabindex='0']")];
  items.find((item) => field && field.compareDocumentPosition(item) & Node.DOCUMENT_POSITION_FOLLOWING)?.focus();
}

/** Opens the menu of the focused item, if it has one. */
export function openItemMenu() {
  document.activeElement?.closest("li")?.querySelector<HTMLElement>("[data-menu]")?.click();
}

export function activateFocused() {
  if (document.activeElement instanceof HTMLElement) document.activeElement.click();
}

/** The view the focused item leads to, if it is a link to one. */
export const focusedView = (): string | undefined =>
  document.activeElement instanceof HTMLElement ? document.activeElement.dataset.view : undefined;

/** Text fields save when they lose focus, so make that happen now. */
export function commitField() {
  if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
}
