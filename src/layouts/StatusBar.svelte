<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import { customize } from "../customize/customize.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import type { Context } from "../keybinds/keymap";
  import { navigation } from "../navigation/navigation.svelte";
  import { app } from "../stores/app.svelte";
  import { terminals } from "../terminal/terminals.svelte";

  const HINTS: Record<Context, readonly string[]> = {
    global: ["palette.open", "terminal.toggle", "focus.next_region"],
    terminal: ["terminal.toggle", "focus.leave_terminal", "palette.open"],
    navigation: ["palette.open", "terminal.toggle", "list.activate", "list.open_in_new_tab", "focus.next_region"],
    content: ["palette.open", "terminal.toggle", "focus.sidebar", "focus.next_region"],
    panel: ["focus.content", "focus.next_region", "layout.move_shortcuts"],
    text: ["focus.leave_field", "palette.open"],
    search: ["search.results", "focus.leave_field", "palette.open"],
    palette: ["palette.previous", "palette.next", "palette.run", "palette.close"],
    dialog: ["dialog.close"],
  };

  const items = $derived(app.config.layout.status_bar);
  // An action without a shortcut has nothing to hint at.
  const hints = $derived(
    HINTS[keyboard.context].flatMap((id) => {
      const key = keyboard.hint(id);
      const action = keyboard.actions.find((candidate) => candidate.id === id);
      return key && action ? [{ id, key, title: action.title }] : [];
    }),
  );
</script>

<footer class={items.position}>
  {#if items.workspace && customize.workspace}
    <span class="workspace">{customize.workspace}</span>
  {/if}
  {#if items.context}
    <span class="context">{keyboard.context}</span>
  {/if}
  <span class="hints">
    {#if items.hints}
      {#each hints as { id, key, title } (id)}
        <span><Keys chords={[key]} /> {title}</span>
      {/each}
    {/if}
  </span>
  {#if items.terminal && terminals.list.length > 0}
    <span class="terminals">terminals {terminals.list.length}</span>
  {/if}
  {#if items.tab}
    <span class="tab">tab {navigation.position}/{navigation.tabs.length}</span>
  {/if}
</footer>

<style>
  footer {
    background: var(--status-bar-background);
    border-top: var(--border-width) solid var(--border);
    color: var(--foreground-muted);
    display: flex;
    gap: var(--space-4);
    min-height: calc(1lh + 2 * var(--space-1));
    padding: var(--space-1) var(--space-3);
    white-space: nowrap;
  }

  .top {
    border-bottom: var(--border-width) solid var(--border);
    border-top: 0;
  }

  .workspace {
    color: var(--accent);
  }

  .context {
    color: var(--foreground-strong);
  }

  .hints {
    display: flex;
    flex: 1;
    gap: var(--space-4);
    min-width: 0;
    overflow: hidden;
  }
</style>
