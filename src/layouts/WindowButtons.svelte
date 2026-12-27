<script lang="ts">
  import { app } from "../stores/app.svelte";
  import { appWindow } from "../stores/backend";

  let maximized = $state(false);
  // The system can also change this, such as when the window is dragged to an edge.
  const update = async () => (maximized = await appWindow.isMaximized());
  $effect(() => void update());
</script>

<svelte:window onresize={update} />

<!-- Not reached with Tab, like a title bar's own. The command palette has the same actions. -->
<div>
  <button tabindex="-1" aria-label="Minimize" title="Minimize" onclick={() => appWindow.minimize()}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
  </button>
  <button
    tabindex="-1"
    aria-label={maximized ? "Restore" : "Maximize"}
    title={maximized ? "Restore" : "Maximize"}
    onclick={() => appWindow.toggleMaximize()}
  >
    <svg viewBox="0 0 10 10" aria-hidden="true">
      <path d={maximized ? "M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" : "M.5.5h9v9h-9z"} />
    </svg>
  </button>
  <button class="quit" tabindex="-1" aria-label="Close MOTH" title="Close MOTH" onclick={app.quit}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M.5.5l9 9M9.5.5l-9 9" /></svg>
  </button>
</div>

<style>
  div {
    align-self: stretch;
    display: flex;
    flex: none;
  }

  button {
    align-items: center;
    background: none;
    border: 0;
    border-radius: 0;
    color: var(--foreground-muted);
    display: flex;
    justify-content: center;
    padding: 0;
    width: 2.75rem;
  }

  button:hover {
    color: var(--foreground-strong);
  }

  button.quit:hover {
    background: var(--danger);
    color: var(--background);
  }

  svg {
    fill: none;
    height: 10px;
    stroke: currentColor;
    width: 10px;
  }
</style>
