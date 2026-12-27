<script lang="ts">
  import { keyboard } from "../keybinds/keyboard.svelte";
  import { navigation } from "../navigation/navigation.svelte";
  import type { View } from "../navigation/views";
  import Keys from "./Keys.svelte";

  let { views }: { views: readonly View[] } = $props();
</script>

<ul data-list data-context="navigation">
  {#each views as view (view.id)}
    <li>
      <button data-view={view.id} onclick={() => navigation.open(view.id)}>
        <span class="title">{view.title}</span>
        <span class="muted">{view.summary}</span>
        <span><Keys chords={keyboard.keymap.activeKeys(`view.${view.id}`)} /></span>
      </button>
    </li>
  {/each}
</ul>

<style>
  ul {
    border-top: var(--border-width) solid var(--border);
    margin-top: var(--space-3);
    max-width: 76ch;
  }

  button {
    background: none;
    border: 0;
    border-bottom: var(--border-width) solid var(--border);
    display: grid;
    gap: var(--space-3);
    grid-template-columns: minmax(16ch, auto) 1fr auto;
    padding: var(--space-2);
    text-align: left;
    width: 100%;
  }

  .title {
    color: var(--foreground-strong);
  }
</style>
