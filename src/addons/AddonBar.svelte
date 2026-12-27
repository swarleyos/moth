<script lang="ts">
  import { navigation } from "../navigation/navigation.svelte";
  import type { Addon, Contribution } from "../stores/backend";
  import { viewId } from "./addons.svelte";
  import AddonView from "./AddonView.svelte";

  let { addon, tab }: { addon: Addon; tab: Contribution } = $props();

  const id = $derived(viewId(addon.id, tab.id));
  const page = $derived(addon.tabs.find((other) => !other.bar));
</script>

<section data-region={id} data-context="panel" tabindex="-1" aria-label="{tab.title}, from the addon {addon.name}">
  <!-- Says where the bar comes from, so an addon cannot pass for a part of MOTH. -->
  {#if page}
    <button class="name" title="Open {page.title}" onclick={() => navigation.open(viewId(addon.id, page.id))}>
      {addon.name}
    </button>
  {:else}
    <span class="name">{addon.name}</span>
  {/if}
  <AddonView {addon} {tab} bar />
</section>

<style>
  section {
    align-items: baseline;
    border-top: var(--border-width) solid var(--border);
    display: flex;
    flex: none;
    gap: var(--space-3);
    max-height: 30vh;
    overflow: auto;
    padding: var(--space-2) var(--space-3);
  }

  section:focus {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .name {
    background: none;
    border: 0;
    color: var(--foreground-muted);
    padding-inline: 0;
  }
</style>
