<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import Modal from "../components/Modal.svelte";
  import { palette } from "./palette.svelte";

  let list: HTMLElement;

  $effect(() => {
    void palette.selected;
    list.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" });
  });
</script>

<Modal label="Command palette" context="palette" onclose={palette.close}>
  <!-- Focus stays in the field. The list only shows which entry is selected. -->
  <input
    type="text"
    role="combobox"
    aria-label="Search commands"
    aria-expanded="true"
    aria-controls="palette-results"
    aria-activedescendant={palette.selected ? `palette-${palette.selected.id.replaceAll(" ", "-")}` : undefined}
    placeholder="Type a command, theme, tab or setting"
    autocomplete="off"
    spellcheck="false"
    bind:value={palette.query}
  />
  <div class="results" id="palette-results" role="listbox" aria-label="Commands" tabindex="-1" bind:this={list}>
    {#each palette.results as entry (entry.id)}
      <button
        type="button"
        role="option"
        id="palette-{entry.id.replaceAll(' ', '-')}"
        aria-selected={entry === palette.selected}
        tabindex="-1"
        onclick={() => palette.run(entry)}
      >
        <span>{entry.title}</span>
        {#if entry.hint === "current"}
          <span class="muted">current</span>
        {:else if entry.hint}
          <Keys chords={[entry.hint]} />
        {/if}
      </button>
    {:else}
      <p class="muted">Nothing matches.</p>
    {/each}
  </div>
</Modal>

<style>
  input {
    width: 100%;
  }

  .results {
    margin-top: var(--space-2);
    max-height: 50vh;
    overflow-y: auto;
  }

  button {
    background: none;
    border: 0;
    display: flex;
    gap: var(--space-4);
    justify-content: space-between;
    text-align: left;
    width: 100%;
  }

  button[aria-selected="true"] {
    background: var(--background-selected);
    color: var(--foreground-strong);
  }
</style>
