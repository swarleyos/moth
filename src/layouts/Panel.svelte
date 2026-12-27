<script lang="ts">
  import type { Snippet } from "svelte";

  import { app } from "../stores/app.svelte";
  import type { PanelInfo } from "./panels";

  let { panel, children }: { panel: PanelInfo; children: Snippet } = $props();

  const current = $derived(app.panel(panel.id));
  const vertical = $derived(current.position === "bottom");

  let content: HTMLElement;
  let dragging = false;

  function startDrag(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
  }

  function drag(event: PointerEvent) {
    if (!dragging) return;
    const { left, right, bottom } = content.getBoundingClientRect();
    const size = {
      left: event.clientX - left,
      right: right - event.clientX,
      bottom: bottom - event.clientY,
    }[current.position];
    app.previewPanelSize(panel.id, size);
  }

  function endDrag() {
    if (!dragging) return;
    dragging = false;
    void app.savePanelSize(panel.id);
  }
</script>

<div class={["panel", current.position]}>
  <div class="content" style:--size="{current.size}px" bind:this={content}>{@render children()}</div>
  <div
    class="handle"
    role="separator"
    aria-orientation={vertical ? "horizontal" : "vertical"}
    aria-label="{panel.title} size"
    aria-valuenow={current.size}
    aria-valuemin={current.limits.min}
    aria-valuemax={current.limits.max}
    onpointerdown={startDrag}
    onpointermove={drag}
    onlostpointercapture={endDrag}
  ></div>
</div>

<style>
  /* Several panels can share a side. They shrink before the main area does. */
  .panel {
    display: flex;
    flex: 0 1 auto;
    min-height: 0;
    min-width: 0;
  }

  .right {
    flex-direction: row-reverse;
  }

  .bottom {
    flex-direction: column-reverse;
  }

  /* The main area always keeps some room, however small the window is. */
  .content {
    display: grid;
    flex: 0 1 auto;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    max-width: 40vw;
    min-height: 0;
    min-width: 0;
    width: var(--size);
  }

  @media (max-width: 800px) {
    .content {
      max-width: 30vw;
    }
  }

  .bottom .content {
    height: var(--size);
    max-height: 60vh;
    max-width: none;
    width: auto;
  }

  .handle {
    --line: var(--border-width) solid var(--border);
    cursor: col-resize;
    flex: none;
    touch-action: none;
    width: 6px;
  }

  .handle:hover,
  .handle:active {
    --line: var(--border-width) solid var(--accent);
  }

  .left .handle {
    border-left: var(--line);
  }

  .right .handle {
    border-right: var(--line);
  }

  .bottom .handle {
    border-bottom: var(--line);
    cursor: row-resize;
    height: 6px;
    width: auto;
  }
</style>
