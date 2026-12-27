<script lang="ts" module>
  export interface Entry {
    label: string;
    run: () => unknown;
  }
  export interface Row {
    id: string;
    title: string;
    detail: string;
    current?: boolean;
    menu: readonly Entry[];
  }
</script>

<script lang="ts">
  import { tick } from "svelte";

  import ItemMenu from "../addons/ItemMenu.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";

  interface Props {
    label: string;
    rows: readonly Row[];
    empty?: string;
    onopen: (id: string) => unknown;
  }
  let { label, rows, empty = "None yet.", onopen }: Props = $props();

  let list: HTMLElement;
  let menu = $state.raw<{ row: Row; at: { x: number; y: number } } | null>(null);
  /** The row Tab stops at. */
  let focused = $state("");
  const tabStop = $derived((rows.find(({ id }) => id === focused) ?? rows.find((row) => row.current) ?? rows[0])?.id);

  const buttonOf = (id: string) =>
    [...list.querySelectorAll<HTMLElement>("[data-row]")].find((button) => button.dataset.row === id);

  function openMenu(row: Row, at?: { x: number; y: number }) {
    const button = buttonOf(row.id)!;
    button.focus();
    const { right, bottom } = button.parentElement!.getBoundingClientRect();
    menu = { row, at: at ?? { x: right, y: bottom } };
  }

  async function choose(entry: Entry) {
    const { id } = menu!.row;
    menu = null;
    await tick();
    await entry.run();
    await tick();
    // Moving a row takes focus away from it, and a deleted one is gone.
    if (document.activeElement === document.body) (buttonOf(id) ?? buttonOf(tabStop ?? ""))?.focus();
  }
</script>

<ul bind:this={list} aria-label={label} data-list data-context="navigation">
  {#each rows as row (row.id)}
    <!-- The keyboard's menu key and Shift+F10 arrive here too. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <li
      class={{ current: row.current }}
      oncontextmenu={(event) => {
        event.preventDefault();
        openMenu(row, event.button === 2 ? { x: event.clientX, y: event.clientY } : undefined);
      }}
    >
      <button
        class="row"
        data-row={row.id}
        aria-current={row.current || undefined}
        tabindex={row.id === tabStop ? 0 : -1}
        onfocus={() => (focused = row.id)}
        onclick={() => onopen(row.id)}
      >
        <span>{row.title}</span>
        <span class="muted">{row.detail}</span>
      </button>
      <button
        class="more"
        data-menu
        tabindex="-1"
        aria-haspopup="menu"
        aria-label={`Options for ${row.title}`}
        title={`Options (${keyboard.hint("list.menu")})`}
        onclick={() => openMenu(row)}>⋯</button
      >
    </li>
  {:else}
    <li class="muted none">{empty}</li>
  {/each}
</ul>

{#if menu}
  <ItemMenu title={menu.row.title} entries={menu.row.menu} at={menu.at} onchoose={choose} onclose={() => (menu = null)} />
{/if}

<style>
  ul {
    border-top: var(--border-width) solid var(--border);
    margin-top: var(--space-2);
  }

  li {
    border-bottom: var(--border-width) solid var(--border);
    display: flex;
  }

  li:hover {
    background: var(--background-hover);
  }

  button {
    background: none;
    border: 0;
  }

  .row {
    display: flex;
    flex: 1;
    gap: var(--space-4);
    justify-content: space-between;
    min-width: 0;
    overflow-wrap: anywhere;
    text-align: left;
  }

  .current .row span:first-child {
    color: var(--accent);
  }

  .none {
    padding: var(--space-1) var(--space-2);
  }

  .more {
    opacity: 0;
  }

  li:hover .more,
  li:focus-within .more {
    opacity: 1;
  }

  @media (hover: none) {
    .more {
      opacity: 1;
    }
  }
</style>
