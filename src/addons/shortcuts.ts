import { keyboard } from "../keybinds/keyboard.svelte";
import { app } from "../stores/app.svelte";
import { backend, type GlobalShortcut } from "../stores/backend";
import { addons, commandId } from "./addons.svelte";

/** The shortcuts of addon commands that the user lets work in other programs. */
export function globalShortcuts(): GlobalShortcut[] {
  // The system takes these keys before MOTH sees them, so they could not be recorded.
  if (keyboard.recording) return [];
  return addons.active
    .filter((addon) => addon.granted.includes("shortcuts.global"))
    .flatMap((addon) =>
      addon.commands
        .filter((command) => command.everywhere)
        .flatMap((command) =>
          keyboard.keymap
            .activeKeys(commandId(addon.id, command.id))
            .map((keys) => ({ keys, addon: addon.id, command: command.id })),
        ),
    );
}

let registering: Promise<unknown> = Promise.resolve();

/** One at a time, so that the last change wins. */
export function registerShortcuts(wanted: GlobalShortcut[]) {
  registering = registering
    .then(() => backend.setGlobalShortcuts(wanted))
    .then((problems) => {
      if (problems.length > 0) app.notify("error", problems.join(". "));
    })
    .catch((error: unknown) => app.notify("error", String(error)));
}
