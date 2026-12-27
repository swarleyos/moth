import type { Context } from "./keymap";

const TEXT_ENTRY = "input:not([type=checkbox]):not([type=radio]):not([type=button]), textarea, select, [contenteditable=true]";

/** The contexts around the focused element, innermost first. "global" is implied. */
export function contextsOf(focused: Element | null): Context[] {
  // Clicking a blank part of a dialog can leave nothing focused. The dialog still has the keyboard.
  const modal = document.querySelector("dialog[open]");
  const from = modal && !modal.contains(focused) ? modal : focused;

  const contexts: Context[] = [];
  for (let region = from?.closest<HTMLElement>("[data-context]"); region; ) {
    contexts.push(region.dataset.context as Context);
    region = region.parentElement?.closest<HTMLElement>("[data-context]");
  }
  // The palette and the terminal have their own rules for their text fields.
  // A search is a text field with a few shortcuts of its own.
  if (from?.matches(TEXT_ENTRY) && contexts[0] !== "palette" && contexts[0] !== "terminal")
    contexts.splice(contexts[0] === "search" ? 1 : 0, 0, "text");
  return contexts;
}
