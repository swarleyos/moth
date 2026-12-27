<script lang="ts">
  import { tick } from "svelte";

  import { focusRegion } from "../navigation/focus";
  import { app } from "../stores/app.svelte";
  import type { Addon, Block, Contribution, Item, MenuEntry, PlainBlock } from "../stores/backend";
  import { addons } from "./addons.svelte";
  import Blocks from "./Blocks.svelte";
  import ItemMenu from "./ItemMenu.svelte";

  interface Props {
    addon: Addon;
    tab: Contribution;
    /** Whether it is a bar below the tabs. */
    bar?: boolean;
  }
  let { addon, tab, bar = false }: Props = $props();

  // Settings change `addon`, and that must not open the tab again.
  const addonId = $derived(addon.id);
  const tabId = $derived(tab.id);
  const content = $derived(addons.content(addonId, tabId));

  $effect(() => {
    // Reloading the configuration stops every addon.
    void app.loads;
    return addons.showTab(addonId, tabId);
  });

  /** Blocks above the columns, the columns, and the blocks that stay below them. */
  const parts = $derived.by(() => {
    const blocks = content?.blocks ?? [];
    const at = blocks.findIndex((block) => block.type === "columns");
    const plain = (list: readonly Block[]) => list.filter((block): block is PlainBlock => block.type !== "columns");
    const columns = blocks[at];
    return {
      above: plain(at === -1 ? blocks : blocks.slice(0, at)),
      columns: columns?.type === "columns" ? columns : null,
      below: plain(at === -1 ? [] : blocks.slice(at + 1)),
    };
  });

  interface Menu {
    item: Item;
    entries: readonly MenuEntry[];
    at: { x: number; y: number };
  }
  let menu = $state.raw<Menu | null>(null);

  function openMenu(row: HTMLElement, item: Item, entries: readonly MenuEntry[], at?: Menu["at"]) {
    // Closing the menu gives focus back to where it was.
    row.focus();
    const { right, bottom } = row.parentElement!.getBoundingClientRect();
    menu = { item, entries, at: at ?? { x: right, y: bottom } };
  }

  async function closeMenu() {
    menu = null;
    await tick();
    // The item may be gone.
    if (document.activeElement === document.body) focusRegion(region());
  }

  async function chooseFromMenu({ action, value }: MenuEntry) {
    const item = menu?.item.id;
    await closeMenu();
    act(action, { item, value });
  }

  let root: HTMLElement;
  /** Where focus goes if what had it is gone. */
  const region = () => root?.closest<HTMLElement>("[data-region]")?.dataset.region ?? "content";
  /** What had focus before an update, and its place if it was in a list. */
  let before: { element: HTMLElement; list: Element | null; at: number } | null = null;
  const itemsOf = (list: Element) => [...list.querySelectorAll<HTMLElement>("[data-item]")];
  $effect.pre(() => {
    void content;
    const element = document.activeElement;
    before = null;
    if (element instanceof HTMLElement && root?.contains(element)) {
      const list = element.closest("[data-list]");
      before = { element, list, at: list ? itemsOf(list).indexOf(element) : -1 };
    }
  });
  // The addon may have moved the item that had focus, or taken it away.
  $effect(() => {
    void content;
    const had = before;
    if (!had) return;
    void tick().then(() => {
      if (document.activeElement !== document.body) return;
      const items = had.list?.isConnected ? itemsOf(had.list) : [];
      const next = had.element.isConnected ? had.element : items[Math.min(had.at, items.length - 1)];
      if (next) next.focus();
      else focusRegion(region());
    });
  });

  const act = (action: string, value?: unknown) => addons.act(addonId, tabId, action, value);

  /** Fields the user has changed. The addon's answer decides what they show. */
  const submitted = new Set<HTMLInputElement | HTMLSelectElement>();
  function submit(field: HTMLInputElement | HTMLSelectElement, action: string, value: unknown) {
    submitted.add(field);
    act(action, value);
  }
  $effect(() => {
    void content;
    for (const field of submitted) {
      if (field instanceof HTMLInputElement && field.type === "checkbox") field.checked = field.dataset.value === "true";
      else field.value = field.dataset.value ?? "";
    }
    submitted.clear();
  });
</script>

{#snippet group(blocks: readonly PlainBlock[])}
  <Blocks {blocks} {act} {submit} {openMenu} />
{/snippet}

<div class={{ bar, fill: parts.columns && !bar }} bind:this={root} aria-busy={!content}>
  {#if !bar}
    <header>
      <h1>{tab.title}</h1>
      <p class="muted">From the addon {addon.name}</p>
    </header>
  {/if}
  {#if content?.error}
    <p class="error selectable">{addon.name} {content.ended ? "has stopped" : "could not show this tab"}: {content.error}</p>
    <button onclick={() => addons.openTab(addonId, tabId)}>{content.ended ? "Start again" : "Try again"}</button>
  {/if}
  {#if parts.above.length > 0}
    <div class="blocks">{@render group(parts.above)}</div>
  {/if}
  {#if parts.columns}
    <div class="columns">
      <div class="blocks">{@render group(parts.columns.side)}</div>
      <div class="blocks">{@render group(parts.columns.main)}</div>
    </div>
  {/if}
  {#if parts.below.length > 0}
    <div class="blocks">{@render group(parts.below)}</div>
  {/if}
</div>

{#if menu}
  <ItemMenu title={menu.item.title} entries={menu.entries} at={menu.at} onchoose={chooseFromMenu} onclose={closeMenu} />
{/if}

<style>
  /* Buttons and fields that follow each other share a line. */
  .blocks {
    align-content: flex-start;
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
    margin-top: var(--space-4);
    max-width: 96ch;
  }

  .error {
    color: var(--danger);
    margin: var(--space-4) 0 var(--space-2);
  }

  /* A bar is one line, or as few as it fits on. */
  .bar {
    flex: 1;
    min-width: 0;
  }

  .bar .blocks {
    margin: 0;
    max-width: none;
  }

  .bar .blocks :global(input[type="range"]) {
    width: 7rem;
  }

  .bar .blocks :global(h2),
  .bar .blocks :global(p) {
    flex: 0 1 auto;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* With columns, the tab is as high as the window, and each column scrolls by itself. */
  .fill {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 24rem;
  }

  .fill header {
    display: flex;
    gap: var(--space-3);
  }

  .fill .blocks {
    max-width: none;
  }

  .columns {
    display: grid;
    flex: 1;
    gap: var(--space-4);
    grid-template-columns: minmax(22ch, 1fr) minmax(0, 3fr);
    margin-top: var(--space-4);
    min-height: 0;
  }

  .columns .blocks {
    margin: 0;
    overflow: auto;
  }

  .columns .blocks:first-child {
    border-right: var(--border-width) solid var(--border);
    padding-right: var(--space-4);
  }

  .columns + .blocks {
    border-top: var(--border-width) solid var(--border);
    margin-top: 0;
    padding-top: var(--space-3);
  }
</style>
