<script lang="ts">
  import { keyboard } from "../keybinds/keyboard.svelte";
  import { app } from "../stores/app.svelte";

  const chosen = $derived(app.config.settings.interface.theme);
  const problems = $derived([
    ...app.config.problems,
    ...(app.theme.id === chosen
      ? []
      : [{ file: "settings.toml", message: `The theme "${chosen}" is not available. Using ${app.theme.name}.` }]),
    ...keyboard.keymap.problems.map((message) => ({ file: "keybinds.toml", message })),
  ]);
</script>

{#if problems.length > 0}
  <section aria-label="Configuration problems">
    <h2>Configuration problems</h2>
    <ul>
      {#each problems as { file, message }, i (i)}
        <li class="selectable"><strong>{file}</strong> {message}</li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  section {
    border-left: 2px solid var(--danger);
    margin-bottom: var(--space-6);
    padding-left: var(--space-3);
  }

  h2 {
    color: var(--danger);
  }

  li {
    white-space: pre-wrap;
  }
</style>
