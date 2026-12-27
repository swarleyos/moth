<script lang="ts">
  import type { Block } from "../stores/backend";

  interface Props {
    block: Extract<Block, { type: "search" }>;
    act: (action: string, value?: unknown) => void;
    focusNew: (element: HTMLElement) => void;
  }
  let { block, act, focusNew }: Props = $props();

  /** What was typed and the addon has not answered yet, oldest first. */
  let waiting: string[] = [];

  /** Answers come later than typing, so an old one must not undo what was typed since. */
  function show(field: HTMLInputElement) {
    const { value } = block;
    const at = waiting.indexOf(value);
    if (at !== -1) waiting.splice(0, at + 1);
    else if (waiting.length === 0 && field.value !== value) field.value = value;
  }

  function type(field: HTMLInputElement) {
    waiting.push(field.value);
    act(block.action, field.value);
  }
</script>

<label>
  {block.label}
  <input
    type="text"
    spellcheck="false"
    autocomplete="off"
    data-context="search"
    data-focus="true"
    {@attach focusNew}
    {@attach show}
    oninput={(event) => type(event.currentTarget)}
    onkeydown={(event) => {
      if (event.key === "Enter" && !event.isComposing) act(block.enter, event.currentTarget.value);
    }}
    onblur={(event) => {
      waiting = [];
      event.currentTarget.value = block.value;
    }}
  />
</label>

<style>
  label {
    align-items: center;
    display: flex;
    flex: 0 1 60ch;
    gap: var(--space-2);
  }

  input {
    flex: 1;
    min-width: 0;
  }
</style>
