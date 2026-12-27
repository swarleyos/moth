<script lang="ts">
  import { tick } from "svelte";

  import Section from "../components/Section.svelte";
  import { focusRegion } from "../navigation/focus";
  import { app } from "../stores/app.svelte";
  import { backend, type AddonOrigin, type InstallResult } from "../stores/backend";
  import AddonDialog from "./AddonDialog.svelte";
  import AddonDirectory from "./AddonDirectory.svelte";

  let path = $state("");
  let busy = $state(false);
  let error = $state("");
  /** A package that would replace an installed addon, waiting for the user to agree. */
  let replacing = $state.raw<(Extract<InstallResult, { result: "exists" }> & { origin: AddonOrigin }) | null>(null);
  let status: HTMLElement;
  let openId = $state<string | null>(null);

  const open = $derived(app.addons.find((addon) => addon.id === openId));

  async function install(origin: AddonOrigin, replace = false) {
    if (busy) return;
    status.scrollIntoView({ block: "nearest" });
    error = "";
    replacing = null;
    busy = true;
    try {
      const result = await app.installAddon(origin, replace);
      if (result.result === "exists") {
        replacing = { ...result, origin };
        return;
      }
      if ("from" in origin) path = "";
      // Nothing is allowed yet, so go straight to where the user decides.
      openId = result.id;
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
      await tick();
      status.scrollIntoView({ block: "nearest" });
    }
  }

  async function update(source: string) {
    await close();
    await install({ from: source });
  }

  async function toggle(box: HTMLInputElement, id: string) {
    const enabled = box.checked;
    // If it was refused, the box must not claim otherwise.
    if (!(await app.changeAddons(() => backend.setAddonEnabled(id, enabled)))) box.checked = !enabled;
  }

  async function close() {
    openId = null;
    await tick();
    // The addon's row may be gone.
    if (document.activeElement === document.body) focusRegion("content");
  }
</script>

<h1>Addons</h1>
<p class="muted">Addons run apart from MOTH, and only get the permissions you give them.</p>

<div class="installed">
  {#if app.addons.length > 0}
    <div class="row head muted" aria-hidden="true">
      <span>Name</span><span>Version</span><span>Author</span><span>Description</span><span>On</span>
    </div>
  {/if}
  <ul data-list data-context="navigation" aria-label="Installed addons">
    {#each app.addons as addon, i (addon.id)}
      {const problem = $derived(addon.enabled && addon.problem)}
      <li class="row">
        <span class="name">
          <button data-addon={addon.id} tabindex={i === 0 ? 0 : -1} onclick={() => (openId = addon.id)}>{addon.name}</button>
          {#if addon.signature.state === "valid" && addon.signature.official}<span class="muted">official</span>{/if}
        </span>
        <span class="version">{addon.version}</span>
        <span class="author">{addon.author}</span>
        <span class="description muted">{addon.description}</span>
        <label class="toggle">
          <input
            type="checkbox"
            data-beside
            aria-label="{addon.name} is on"
            checked={addon.enabled}
            onchange={(event) => toggle(event.currentTarget, addon.id)}
          />
          <span class={{ problem }}>{problem ? "cannot run" : addon.enabled ? "on" : "off"}</span>
        </label>
      </li>
    {:else}
      <li class="muted none">No addons are installed.</li>
    {/each}
  </ul>
</div>

<h2>Install</h2>
<form
  onsubmit={(event) => {
    event.preventDefault();
    void install({ from: path });
  }}
>
  <label for="addon-path">Package, folder or git address</label>
  <input
    id="addon-path"
    type="text"
    spellcheck="false"
    placeholder="Full path, or https://…"
    bind:value={path}
    oninput={() => (replacing = null)}
  />
  <button disabled={!path.trim()}>Install</button>
</form>
<div role="status" bind:this={status}>
  {#if busy}
    <p>Getting the addon…</p>
  {:else if error}
    <p class="problem selectable">Not installed: {error}</p>
  {:else if replacing}
    {const found = $derived(replacing)}
    <p class={{ problem: found.author === "other" }}>
      {found.name} {found.installed} is already installed{found.author === "same"
        ? ", and this one is signed by the same author"
        : found.author === "other"
          ? ", but this one is not signed by the same author. It may be somebody else's"
          : ""}.
    </p>
    <p>
      Replacing it with version {found.version} keeps its settings and data{found.author === "same"
        ? ", and the permissions you gave it. Anything new that it asks for stays off until you allow it."
        : ", and turns it off until you have checked its permissions."}
    </p>
    <button onclick={() => install(found.origin, true)}>Replace</button>
  {/if}
</div>
<p class="muted selectable">{app.paths.addons}</p>

<div class="directory">
  {#if app.officialAddress}
    <Section id="official-addons" title="Official addons" summary="Made by the MOTH project">
      <AddonDirectory source="official" oninstall={(id) => install({ source: "official", listed: id })} />
    </Section>
  {/if}
  <Section id="addon-directory" title="Addon directory" summary="Find addons that others have published">
    <AddonDirectory source="community" oninstall={(id) => install({ source: "community", listed: id })} />
  </Section>
</div>

{#if open}
  {const source = $derived(open.source)}
  <AddonDialog addon={open} onclose={close} onupdate={() => update(source)} />
{/if}

<style>
  .installed {
    container-type: inline-size;
    margin: var(--space-4) 0 var(--space-6);
    max-width: 112ch;
  }

  ul {
    border-top: var(--border-width) solid var(--border);
  }

  .row {
    display: grid;
    gap: var(--space-1) var(--space-3);
    grid-template-columns: minmax(0, 3fr) 8ch minmax(0, 3fr) minmax(0, 7fr) 13ch;
    overflow-wrap: anywhere;
    padding: var(--space-1) var(--space-2);
  }

  li.row {
    border-bottom: var(--border-width) solid var(--border);
    position: relative;
  }

  li.row:hover {
    background: var(--background-hover);
  }

  .name button {
    background: none;
    border: 0;
    color: var(--foreground-strong);
    outline: none;
    padding: 0;
    text-align: left;
  }

  /* The whole row opens the addon, except for its toggle. */
  .name button::after {
    content: "";
    inset: 0;
    position: absolute;
  }

  .name button:focus-visible::after {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(-1 * var(--focus-width));
  }

  .toggle {
    align-items: center;
    align-self: start;
    display: flex;
    gap: var(--space-2);
    position: relative;
  }

  /* Without room for columns, the description goes below. */
  @container (max-width: 44rem) {
    .head {
      display: none;
    }

    .row {
      grid-template-columns: minmax(0, 5fr) 8ch minmax(0, 3fr) 13ch;
    }

    .toggle {
      grid-area: 1 / 4;
    }

    .description {
      grid-area: 2 / 1 / auto / -1;
    }
  }

  .none {
    padding: var(--space-2) 0;
  }

  form {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  form input {
    flex: 0 1 48ch;
    min-width: 0;
  }

  p {
    margin-top: var(--space-2);
    max-width: 96ch;
  }

  [role="status"] button {
    margin-top: var(--space-2);
  }

  .directory {
    margin-top: var(--space-6);
  }

  .problem {
    color: var(--danger);
  }
</style>
