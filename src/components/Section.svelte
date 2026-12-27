<script lang="ts" module>
  /** What the user has opened. Everything starts closed, and stays as it was until MOTH quits. */
  const opened = $state<Record<string, boolean>>({});
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Unique among all sections. */
    id: string;
    title: string;
    summary?: string;
    /** Whether it is inside another section. */
    nested?: boolean;
    children: Snippet;
  }
  let { id, title, summary = "", nested = false, children }: Props = $props();
</script>

<details {id} class={{ nested }} data-section bind:open={() => opened[id] ?? false, (open) => (opened[id] = open)}>
  <summary>
    <svelte:element this={nested ? "h3" : "h2"}>{title}</svelte:element>
    <span class="muted">{summary}</span>
  </summary>
  <div class="body">{@render children()}</div>
</details>

<style>
  details {
    border-bottom: var(--border-width) solid var(--border);
    max-width: 76ch;
  }

  .nested {
    border-bottom: 0;
  }

  summary {
    cursor: pointer;
    display: grid;
    gap: var(--space-3);
    grid-template-columns: 1ch minmax(16ch, auto) 1fr;
    padding: var(--space-2);
  }

  .nested summary {
    padding-left: 0;
  }

  summary:hover {
    background: var(--background-hover);
  }

  summary::before {
    color: var(--accent);
    content: "+";
  }

  [open] > summary::before {
    content: "−";
  }

  .body {
    padding: var(--space-2) var(--space-2) var(--space-4) calc(1ch + var(--space-2) + var(--space-3));
  }

  .nested .body {
    padding: var(--space-1) 0 var(--space-3);
  }
</style>
