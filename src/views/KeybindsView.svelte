<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import type { Action } from "../keybinds/keymap";
  import { app } from "../stores/app.svelte";
  import KeybindEditor from "./KeybindEditor.svelte";

  const CONTEXTS = [...new Set(keyboard.actions.map((action) => action.context))];

  let query = $state("");
  let context = $state("");
  let show = $state<"all" | "changed" | "none">("all");
  /** Shows only what this shortcut does. */
  let pressed = $state("");
  let listening = $state(false);
  let editing = $state.raw<Action | null>(null);
  let confirmingReset = $state(false);
  /** The row Tab stops at. Arrow keys move between rows. */
  let current = $state("");

  const keymap = $derived(keyboard.keymap);
  const changed = $derived(keyboard.actions.filter((action) => keyboard.isChanged(action.id)));
  const rows = $derived(
    keyboard.actions.filter((action) => {
      if (context && action.context !== context) return false;
      const chords = keymap.keys.get(action.id) ?? [];
      if (show === "changed" && !keyboard.isChanged(action.id)) return false;
      if (show === "none" && chords.length > 0) return false;
      if (pressed && !chords.includes(pressed)) return false;
      const text = [action.title, action.id, ...chords].join(" ").toLowerCase();
      return query.toLowerCase().split(/\s+/).every((word) => text.includes(word));
    }),
  );
  const tabStop = $derived(rows.some((row) => row.id === current) ? current : rows[0]?.id);

  async function find() {
    pressed = "";
    listening = true;
    pressed = (await keyboard.record()) ?? "";
    listening = false;
  }
  $effect(() => () => keyboard.cancelRecording());

  async function resetAll() {
    if (!confirmingReset) {
      confirmingReset = true;
      return;
    }
    confirmingReset = false;
    await keyboard.setKeys(Object.fromEntries(changed.map((action) => [action.id, null])));
  }
</script>

<h1>Keybinds</h1>
<p class="muted">Choose an action to change its shortcuts. They are kept in keybinds.toml.</p>

<div class="tools">
  <input type="search" aria-label="Search actions" placeholder="Search by action or key" bind:value={query} />
  <select aria-label="Context" bind:value={context}>
    <option value="">All contexts</option>
    {#each CONTEXTS as name (name)}
      <option value={name}>{name}</option>
    {/each}
  </select>
  <select aria-label="Show" bind:value={show}>
    <option value="all">All actions</option>
    <option value="changed">Changed</option>
    <option value="none">Without a shortcut</option>
  </select>
  <button onclick={find}>{listening ? "Press a shortcut…" : "Find by pressing"}</button>
  <button disabled={changed.length === 0} onclick={resetAll} onblur={() => (confirmingReset = false)}>
    {confirmingReset ? `Press again to reset ${changed.length} changed` : "Reset all"}
  </button>
</div>

{#if pressed}
  <p role="status">
    Showing what <Keys chords={[pressed]} /> does. <button onclick={() => (pressed = "")}>Show all</button>
  </p>
{/if}

{#if keymap.conflicts.length > 0}
  <section aria-label="Conflicts">
    <h2>Conflicts</h2>
    <ul>
      {#each keymap.conflicts as { chord, context, winner, losers } (`${context} ${chord}`)}
        <li><Keys chords={[chord]} /> in {context} runs {winner}, not {losers.join(", ")}</li>
      {/each}
    </ul>
  </section>
{/if}

<ul class="actions" aria-label="Actions" data-list data-context="navigation">
  {#each rows as action (action.id)}
    {const chords = $derived(keymap.keys.get(action.id) ?? [])}
    <li>
      <button
        data-action={action.id}
        tabindex={action.id === tabStop ? 0 : -1}
        onfocus={() => (current = action.id)}
        onclick={() => (editing = action)}
      >
        <span>{action.title}</span>
        <span>
          {#if chords.length > 0}<Keys {chords} />{:else}<span class="muted">none</span>{/if}
        </span>
        <span class="muted">{action.context}</span>
        <span class="muted">{keyboard.isChanged(action.id) ? "changed" : ""}</span>
      </button>
    </li>
  {:else}
    <li class="muted">Nothing matches.</li>
  {/each}
</ul>

<p class="muted selectable">{app.paths.config}</p>
<button onclick={app.reload}>Reload configuration</button>

{#if editing}
  <KeybindEditor action={editing} onclose={() => (editing = null)} />
{/if}

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }

  input {
    flex: 0 1 32ch;
    min-width: 0;
  }

  section,
  [role="status"] {
    margin-top: var(--space-4);
  }

  section h2 {
    color: var(--danger);
  }

  .actions {
    border-top: var(--border-width) solid var(--border);
    margin: var(--space-4) 0;
    max-width: 96ch;
  }

  .actions button {
    background: none;
    border: 0;
    border-bottom: var(--border-width) solid var(--border);
    display: grid;
    gap: var(--space-3);
    grid-template-columns: minmax(0, 3fr) minmax(0, 4fr) 10ch 7ch;
    text-align: left;
    width: 100%;
  }
</style>
