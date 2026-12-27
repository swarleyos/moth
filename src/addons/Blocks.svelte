<script lang="ts">
  import { keyboard } from "../keybinds/keyboard.svelte";
  import Search from "./Search.svelte";
  import Slider from "./Slider.svelte";
  import type { Block, Item, MenuEntry } from "../stores/backend";

  type Field = HTMLInputElement | HTMLSelectElement;
  interface Props {
    blocks: readonly Exclude<Block, { type: "columns" }>[];
    act: (action: string, value?: unknown) => void;
    /** For fields: the addon's answer decides what they show. */
    submit: (field: Field, action: string, value: unknown) => void;
    openMenu: (row: HTMLElement, item: Item, menu: readonly MenuEntry[], at?: { x: number; y: number }) => void;
  }
  let { blocks, act, submit, openMenu }: Props = $props();

  /** Named by what they do, so that a new block does not rebuild the ones around it. */
  const keyed = $derived.by(() => {
    const counts = new Map<string, number>();
    return blocks.map((block) => {
      const name = `${block.type} ${"action" in block ? block.action : ""}`;
      const nth = counts.get(name) ?? 0;
      counts.set(name, nth + 1);
      return { key: `${name} ${nth}`, block };
    });
  });

  /** Moves focus to a block that has just appeared, but only from elsewhere in the content. */
  function focusNew(element: HTMLElement) {
    const from = document.activeElement;
    const main = element.closest("main");
    if (!element.dataset.focus || !main || !(from === document.body || main.contains(from))) return;
    element.focus();
    if (element instanceof HTMLInputElement) element.select();
  }

  const rowOf = (element: HTMLElement) => element.closest("li")!.querySelector<HTMLElement>("[data-item]")!;
  /** The item that Tab reaches: the current one, or else the first. */
  const entrance = (items: readonly Item[]) => Math.max(items.findIndex((item) => item.current), 0);
</script>

{#each keyed as { key, block } (key)}
  {#if block.type === "heading"}
    <h2>{block.text}</h2>
  {:else if block.type === "text"}
    <p class={["selectable", block.tone]}>{block.text}</p>
  {:else if block.type === "button"}
    <button data-focus={block.focus || undefined} {@attach focusNew} onclick={() => act(block.action)}>{block.label}</button>
  {:else if block.type === "input"}
    <label>
      {block.label}
      <input
        type="text"
        spellcheck="false"
        value={block.value}
        data-value={block.value}
        data-focus={block.focus || undefined}
        {@attach focusNew}
        onchange={(event) => submit(event.currentTarget, block.action, event.currentTarget.value)}
      />
    </label>
  {:else if block.type === "search"}
    <Search {block} {act} {focusNew} />
  {:else if block.type === "checkbox"}
    <label>
      <input
        type="checkbox"
        checked={block.checked}
        data-value={block.checked}
        onchange={(event) => submit(event.currentTarget, block.action, event.currentTarget.checked)}
      />
      {block.label}
    </label>
  {:else if block.type === "slider"}
    <Slider {block} {act} {submit} />
  {:else if block.type === "choice"}
    <label>
      {block.label}
      <select
        value={block.value}
        data-value={block.value}
        onchange={(event) => submit(event.currentTarget, block.action, event.currentTarget.value)}
      >
        {#each block.options as option (option.value)}
          <option value={option.value}>{option.label}</option>
        {/each}
      </select>
    </label>
  {:else if block.type === "list"}
    <ul aria-label={block.label} data-list data-context="navigation">
      {#each block.items as item, at (item.id)}
        <!-- The keyboard's menu key and Shift+F10 arrive here too. -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <li
          class={{ current: item.current }}
          oncontextmenu={(event) => {
            if (block.menu.length === 0) return;
            event.preventDefault();
            const byMouse = event.button === 2;
            openMenu(rowOf(event.currentTarget), item, block.menu, byMouse ? { x: event.clientX, y: event.clientY } : undefined);
          }}
        >
          <button
            class="row"
            data-item={item.id}
            aria-current={item.current || undefined}
            tabindex={at === entrance(block.items) ? 0 : -1}
            onclick={() => act(block.action, item.id)}
          >
            <span>{item.title}</span>
            <span class="muted">{item.detail}</span>
          </button>
          {#if block.menu.length > 0}
            <button
              class="more"
              data-menu
              tabindex="-1"
              aria-haspopup="menu"
              aria-label={`Options for ${item.title}`}
              title={`Options (${keyboard.hint("list.menu")})`}
              onclick={(event) => openMenu(rowOf(event.currentTarget), item, block.menu)}>⋯</button
            >
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/each}

<style>
  h2,
  p,
  ul {
    flex: 0 0 100%;
    min-width: 0;
  }

  h2:not(:first-child) {
    margin-top: var(--space-3);
  }

  p {
    white-space: pre-wrap;
  }

  label {
    align-items: center;
    display: flex;
    gap: var(--space-2);
  }

  input {
    min-width: 0;
  }

  .danger {
    color: var(--danger);
  }

  ul {
    border-top: var(--border-width) solid var(--border);
  }

  li {
    border-bottom: var(--border-width) solid var(--border);
    display: flex;
  }

  li:hover {
    background: var(--background-hover);
  }

  li button {
    background: none;
    border: 0;
  }

  .row {
    display: flex;
    flex: 1;
    gap: var(--space-4);
    justify-content: space-between;
    min-width: 0;
    text-align: left;
  }

  .current .row span:first-child {
    color: var(--accent);
  }

  li span {
    overflow-wrap: anywhere;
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
