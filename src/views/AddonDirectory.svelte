<script lang="ts">
  import { onMount } from "svelte";

  import Modal from "../components/Modal.svelte";
  import { navigation } from "../navigation/navigation.svelte";
  import { app } from "../stores/app.svelte";
  import { backend, type AddonSource, type Directory, type Listing } from "../stores/backend";
  import { isNewer, search, SHOWN } from "./directory";
  import { PERMISSIONS } from "./permissions";

  let { source, oninstall }: { source: AddonSource; oninstall: (id: string) => void } = $props();

  let directory = $state.raw<Directory | null>(null);
  let query = $state("");
  let busy = $state(false);
  let error = $state("");
  let open = $state.raw<Listing | null>(null);

  const address = $derived(source === "official" ? app.officialAddress : app.config.settings.network.directory);
  const found = $derived(search(directory?.addons ?? [], query));

  // This reads the copy on this computer. Only the button below downloads anything.
  onMount(async () => {
    if (address) directory = await backend.addonDirectory(source);
  });

  async function refresh() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      directory = await backend.refreshAddonDirectory(source);
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  function progress(listing: Listing): string {
    const installed = app.addons.find((addon) => addon.id === listing.id);
    if (!installed) return "";
    return isNewer(listing.version, installed.version) ? "update" : "installed";
  }
</script>

{#if !address}
  <p class="muted">
    A directory is a list of addons that somebody keeps in a git repository. You have not chosen one, and MOTH does not
    need one.
  </p>
  <button onclick={() => navigation.openSetting("network-directory")}>Choose a directory</button>
{:else}
  <div class="bar">
    <button onclick={refresh}>{directory ? "Get the newest list" : "Get the list"}</button>
    <span class="muted" role="status">
      {#if busy}
        Getting the list…
      {:else if error}
        <span class="problem selectable">Could not get the list: {error}</span>
      {:else if directory}
        {directory.name}, from {new Date(directory.fetched * 1000).toLocaleString()}
      {:else}
        From {address}
      {/if}
    </span>
  </div>
  {#if directory}
    {#if source === "community"}
    <label>
      Search
      <input type="text" id="directory-search" spellcheck="false" autocomplete="off" data-context="search" bind:value={query} />
    </label>
    {/if}
    <ul data-list data-context="navigation" aria-label={source === "official" ? "Official addons" : "Addons in the directory"}>
      {#each found.slice(0, SHOWN) as listing, i (listing.id)}
        <li>
          <button data-item data-listing={listing.id} tabindex={i === 0 ? 0 : -1} onclick={() => (open = listing)}>
            <span class="title">{listing.name} {listing.version}</span>
            <span class="muted">{listing.description}</span>
            <span>{progress(listing)}</span>
          </button>
        </li>
      {:else}
        <li class="muted none">{query ? "Nothing found." : "The list is empty."}</li>
      {/each}
    </ul>
    {#if found.length > SHOWN}
      <p class="muted">{found.length - SHOWN} more. Search to narrow it down.</p>
    {/if}
    {#if directory.problems.length > 0}
      <p class="muted">Left out, because this version of MOTH cannot use them: {directory.problems.length}.</p>
    {/if}
  {/if}
{/if}

{#if open}
  {const listing = $derived(open)}
  <Modal label={listing.name} context="dialog" onclose={() => (open = null)}>
    <h1>{listing.name} {listing.version}</h1>
    <p>{listing.description}</p>
    <p class="muted selectable">{listing.id}, by {listing.author}, from {listing.address}</p>
    <h2>It asks to</h2>
    <ul class="permissions">
      {#each listing.permissions as permission (permission)}
        <li>{PERMISSIONS[permission]} <span class="muted">{permission}</span></li>
      {:else}
        <li class="muted">Nothing.</li>
      {/each}
    </ul>
    <p class="muted">
      This is what the directory says. Nothing is allowed until you decide after installing. MOTH refuses a package that
      is not signed with the key in the directory.
    </p>
    <div class="bar">
      <!-- svelte-ignore a11y_autofocus -->
      <button
        autofocus
        onclick={() => {
          // Once it is closed, `listing` is empty.
          const { id } = listing;
          open = null;
          oninstall(id);
        }}
      >
        {progress(listing) === "update" ? "Update" : progress(listing) ? "Install again" : "Install"}
      </button>
      <button onclick={() => (open = null)}>Close</button>
    </div>
  </Modal>
{/if}

<style>
  .bar,
  label {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  label input {
    flex: 0 1 48ch;
    min-width: 0;
  }

  p {
    margin-top: var(--space-2);
    max-width: 96ch;
    overflow-wrap: anywhere;
  }

  h2 {
    margin-top: var(--space-4);
  }

  ul[data-list] {
    border-top: var(--border-width) solid var(--border);
    margin-top: var(--space-3);
    max-width: 96ch;
  }

  [data-item] {
    background: none;
    border: 0;
    border-bottom: var(--border-width) solid var(--border);
    display: grid;
    gap: var(--space-3);
    grid-template-columns: minmax(0, 2fr) minmax(0, 4fr) 10ch;
    text-align: left;
    width: 100%;
  }

  [data-item] span {
    overflow-wrap: anywhere;
  }

  .title {
    color: var(--foreground-strong);
  }

  .none,
  .permissions li {
    padding: var(--space-1) 0;
  }

  .problem {
    color: var(--danger);
  }
</style>
