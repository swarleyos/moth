<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import Modal from "../components/Modal.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import type { Action, KeyChanges } from "../keybinds/keymap";

  let { action, onclose }: { action: Action; onclose: () => void } = $props();

  const keys = $derived(keyboard.keymap.keys.get(action.id) ?? []);
  let recording = $state(false);
  /** A recorded shortcut waiting for the user to settle a conflict. */
  let pending = $state<string | null>(null);
  let recordButton: HTMLButtonElement;

  const rivals = $derived(pending ? keyboard.keymap.usersOf(pending, action.id).sameContext : []);
  const elsewhere = $derived(
    keys.flatMap((chord) =>
      keyboard.keymap.usersOf(chord, action.id).otherContexts.map((other) => ({ chord, other })),
    ),
  );

  $effect(() => () => keyboard.cancelRecording());

  async function save(changes: KeyChanges) {
    pending = null;
    await keyboard.setKeys(changes);
    // The button that was pressed may be gone.
    recordButton?.focus();
  }

  async function record() {
    pending = null;
    recording = true;
    const chord = await keyboard.record();
    recording = false;
    if (!chord || keys.includes(chord)) return;
    if (keyboard.keymap.usersOf(chord, action.id).sameContext.length > 0) pending = chord;
    else await save({ [action.id]: [...keys, chord] });
  }

  function takeOver(chord: string) {
    const changes: KeyChanges = { [action.id]: [...keys, chord] };
    for (const { id } of rivals) {
      changes[id] = (keyboard.keymap.keys.get(id) ?? []).filter((key) => key !== chord);
    }
    return save(changes);
  }
</script>

<Modal label="Edit shortcuts" context="dialog" {onclose}>
  <h1>{action.title}</h1>
  <p class="muted">{action.id}, in context: {action.context}</p>

  <ul aria-label="Current shortcuts">
    {#each keys as chord (chord)}
      <li>
        <Keys chords={[chord]} />
        <button
          aria-label="Remove {chord}"
          onclick={() => save({ [action.id]: keys.filter((key) => key !== chord) })}>Remove</button
        >
      </li>
    {:else}
      <li class="muted">No shortcut</li>
    {/each}
  </ul>

  {#each elsewhere as { chord, other } (`${chord} ${other.id}`)}
    <p class="muted">
      <Keys chords={[chord]} /> also runs {other.title} in context: {other.context}. The focused context goes first.
    </p>
  {/each}

  <div role="status">
    {#if recording}
      <p>Press the new shortcut. Escape cancels.</p>
    {:else if pending}
      <p class="conflict">
        <Keys chords={[pending]} /> already runs {rivals.map((rival) => rival.title).join(", ")}.
      </p>
    {/if}
  </div>

  <div class="buttons">
    <!-- svelte-ignore a11y_autofocus -->
    <button autofocus bind:this={recordButton} onclick={record}>{recording ? "Listening…" : "Add shortcut"}</button>
    {#if pending}
      {const chord = $derived(pending)}
      <button onclick={() => takeOver(chord)}>Use it here instead</button>
    {/if}
    {#if keyboard.isChanged(action.id)}
      <button onclick={() => save({ [action.id]: null })}>Reset to default</button>
    {/if}
    <button onclick={onclose}>Close</button>
  </div>
</Modal>

<style>
  ul,
  p,
  .buttons {
    margin-top: var(--space-2);
  }

  li {
    align-items: center;
    border-bottom: var(--border-width) solid var(--border);
    display: flex;
    justify-content: space-between;
    padding: var(--space-1) 0;
  }

  .conflict {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
