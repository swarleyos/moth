<script lang="ts">
  import { onDestroy } from "svelte";

  import type { Block } from "../stores/backend";

  interface Props {
    block: Extract<Block, { type: "slider" }>;
    act: (action: string, value?: unknown) => void;
    /** The addon's answer decides what the slider shows. */
    submit: (field: HTMLInputElement, action: string, value: unknown) => void;
  }
  let { block, act, submit }: Props = $props();

  /** Between two updates while dragging. */
  const PAUSE_MS = 50;
  let pause: ReturnType<typeof setTimeout> | undefined;
  /** The value being dragged to, until the addon has been told that dragging is over. */
  let dragged: number | null = null;
  let changed = false;

  function drag(value: number) {
    if (!block.live) return;
    dragged = value;
    changed = true;
    if (pause === undefined) sendLive();
  }

  function sendLive() {
    pause = undefined;
    if (!changed || dragged === null || !block.live) return;
    changed = false;
    act(block.live, dragged);
    pause = setTimeout(sendLive, PAUSE_MS);
  }

  function stopDragging() {
    clearTimeout(pause);
    pause = undefined;
    dragged = null;
  }

  function finish(slider: HTMLInputElement) {
    stopDragging();
    submit(slider, block.action, slider.valueAsNumber);
  }

  /** There is no change event for a slider that was dragged back to where it was. */
  function released(slider: HTMLInputElement) {
    setTimeout(() => {
      if (dragged !== null) finish(slider);
    });
  }

  onDestroy(() => {
    const value = dragged;
    stopDragging();
    if (value !== null) act(block.action, value);
  });
</script>

<label>
  {block.label}
  <input
    type="range"
    min={block.min}
    max={block.max}
    step={block.step}
    data-value={block.value}
    aria-valuetext={block.detail || undefined}
    {@attach (slider: HTMLInputElement) => {
      // Updates must not pull it away from someone who is dragging it.
      if (!slider.matches(":active")) slider.value = String(block.value);
    }}
    oninput={(event) => drag(event.currentTarget.valueAsNumber)}
    onchange={(event) => finish(event.currentTarget)}
    onpointerup={(event) => released(event.currentTarget)}
    onpointercancel={(event) => released(event.currentTarget)}
    onblur={(event) => released(event.currentTarget)}
  />
  <span class="muted">{block.detail}</span>
</label>

<style>
  label {
    align-items: center;
    display: flex;
    gap: var(--space-2);
  }

  input {
    accent-color: var(--accent);
    min-width: 0;
    padding: 0;
  }

  /* So that nothing moves while the digits change. */
  span {
    font-variant-numeric: tabular-nums;
  }
</style>
