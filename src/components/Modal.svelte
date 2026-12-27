<script lang="ts">
  import type { Snippet } from "svelte";

  import { keyboard } from "../keybinds/keyboard.svelte";
  import { registerModal } from "./modal";

  interface Props {
    label: string;
    context: "palette" | "dialog";
    /** Where to put a small menu. Without it, the dialog is in the middle. */
    at?: { x: number; y: number };
    onclose: () => void;
    children: Snippet;
  }
  let { label, context, at, onclose, children }: Props = $props();

  let dialog: HTMLDialogElement;

  $effect(() => {
    const previous = document.activeElement;
    const unregister = registerModal(() => onclose());
    dialog.showModal();
    if (at) {
      // Moved in from the window's edges if it would not fit.
      const { width, height } = dialog.getBoundingClientRect();
      dialog.style.left = `${Math.max(Math.min(at.x, innerWidth - width), 0)}px`;
      dialog.style.top = `${Math.max(Math.min(at.y, innerHeight - height), 0)}px`;
    }
    keyboard.updateContext();
    return () => {
      unregister();
      dialog.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
      keyboard.updateContext();
    };
  });
</script>

<!-- The browser sends "cancel" too, so a dialog can be closed even if its shortcut was removed. -->
<dialog
  bind:this={dialog}
  data-context={context}
  class={{ menu: at }}
  aria-label={label}
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
  onclick={(event) => {
    if (event.target === dialog) onclose();
  }}
>
  <div class="body">{@render children()}</div>
</dialog>

<style>
  dialog {
    background: var(--background-raised);
    border: var(--border-width) solid var(--accent);
    border-radius: var(--border-radius);
    color: inherit;
    margin-top: 12vh;
    max-width: 90vw;
    padding: 0;
    width: 72ch;
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 45%);
  }

  .menu {
    margin: 0;
    max-height: 60vh;
    max-width: min(48ch, 90vw);
    overflow: auto;
    width: max-content;
  }

  .menu::backdrop {
    background: none;
  }

  .body {
    padding: var(--space-3);
  }

  .menu .body {
    padding: var(--space-1);
  }
</style>
