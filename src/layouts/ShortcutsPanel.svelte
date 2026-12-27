<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import type { Context } from "../keybinds/keymap";

  // Focusing this panel to scroll it must not replace what it is showing.
  let shown = $state.raw<readonly Context[]>([]);
  $effect.pre(() => {
    if (!keyboard.contexts.includes("panel")) shown = keyboard.contexts;
  });

  const groups = $derived(
    [...new Set<Context>([...shown, "global"])]
      .map((context) => ({
        context,
        actions: keyboard.actions.filter((action) => action.context === context)
          .map(({ id, title }) => ({ id, title, chords: keyboard.keymap.activeKeys(id) }))
          .filter(({ chords }) => chords.length > 0),
      }))
      .filter(({ actions }) => actions.length > 0),
  );
</script>

<section data-region="shortcuts" data-context="panel" tabindex="-1" aria-label="Shortcuts">
  {#each groups as { context, actions } (context)}
    <h2>{context}</h2>
    <ul>
      {#each actions as { id, title, chords } (id)}
        <li><span>{title}</span> <span><Keys {chords} /></span></li>
      {/each}
    </ul>
  {/each}
</section>

<style>
  section {
    overflow: auto;
    padding: var(--space-2) var(--space-3);
  }

  section:focus {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  ul {
    columns: 38ch;
    column-gap: var(--space-6);
    margin-bottom: var(--space-3);
  }

  li span:last-child {
    text-align: right;
  }

  li {
    break-inside: avoid;
    display: flex;
    gap: var(--space-3);
    justify-content: space-between;
  }
</style>
