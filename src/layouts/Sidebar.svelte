<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import { customize, inOrder } from "../customize/customize.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import { navigation } from "../navigation/navigation.svelte";
  import { app } from "../stores/app.svelte";

  const { order, hidden } = $derived(app.config.layout.sidebar);
  const views = $derived(inOrder(navigation.views, order).filter((view) => !hidden.includes(view.id)));
  /** Tab stops at the current view, or at the first if that one is hidden. */
  const tabStop = $derived((views.find((view) => view.id === navigation.place) ?? views[0])?.id);

  /** How far the mouse moves before a press becomes a drag. */
  const SLACK = 5;
  let list: HTMLElement;
  /** Where a press started, until it is let go. */
  let press: { id: string; y: number } | null = null;
  /** The view being dragged, and the one it would go before. Null is the end. */
  let drag = $state.raw<{ id: string; before: string | null } | null>(null);
  /** Letting go after a drag also counts as a click, which must not open the view. */
  let skipClick = false;

  function startPress(event: PointerEvent, id: string) {
    skipClick = false;
    press = event.button === 0 ? { id, y: event.clientY } : null;
  }

  function movePress(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (!press || (!drag && Math.abs(event.clientY - press.y) < SLACK)) return;
    if (!drag) {
      event.currentTarget.setPointerCapture(event.pointerId);
      skipClick = true;
    }
    const below = [...list.children].findIndex((item) => {
      const { top, height } = item.getBoundingClientRect();
      return event.clientY < top + height / 2;
    });
    drag = { id: press.id, before: views[below]?.id ?? null };
  }

  function drop() {
    if (drag && drag.before !== drag.id) void customize.placeView(drag.id, drag.before);
    cancel();
  }

  function cancel() {
    press = null;
    drag = null;
  }

  function cancelByKey(event: KeyboardEvent) {
    if (!drag || event.key !== "Escape") return;
    event.stopPropagation();
    event.preventDefault();
    cancel();
  }
</script>

<svelte:window onkeydowncapture={cancelByKey} />

<nav data-region="sidebar" data-context="navigation" aria-label="Views">
  <ul data-list bind:this={list} class={{ dragging: drag }}>
    {#each views as view, at (view.id)}
      {const current = $derived(view.id === navigation.place)}
      <li
        class={{
          dragged: drag?.id === view.id,
          before: drag?.before === view.id,
          after: drag?.before === null && at === views.length - 1,
        }}
      >
        <button
          data-view={view.id}
          aria-current={current ? "page" : undefined}
          tabindex={view.id === tabStop ? 0 : -1}
          onclick={() => skipClick || navigation.open(view.id)}
          onpointerdown={(event) => startPress(event, view.id)}
          onpointermove={movePress}
          onpointerup={drop}
          onlostpointercapture={cancel}
          onpointercancel={cancel}
          onauxclick={(event) => event.button === 1 && navigation.openInNewTab(view.id)}
        >
          <span class="marker" aria-hidden="true">{current ? "›" : ""}</span>
          <span class="title">{view.title}</span>
          <Keys chords={[keyboard.hint(`view.${view.id}`)].filter(Boolean)} />
        </button>
      </li>
    {/each}
  </ul>
</nav>

<style>
  nav {
    overflow: hidden auto;
    padding: var(--space-2) 0;
  }

  .dragging button {
    cursor: grabbing;
  }

  .dragged {
    opacity: 0.5;
  }

  /* Where it would go. A shadow takes no room, so nothing moves. */
  .before {
    box-shadow: 0 -2px var(--accent);
  }

  .after {
    box-shadow: 0 2px var(--accent);
  }

  button {
    align-items: baseline;
    background: none;
    border: 0;
    display: flex;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3);
    text-align: left;
    width: 100%;
  }

  button :global(kbd) {
    color: var(--foreground-muted);
  }

  button[aria-current] {
    background: var(--background-selected);
    color: var(--foreground-strong);
  }

  .marker {
    color: var(--accent);
    width: 1ch;
  }

  .title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
