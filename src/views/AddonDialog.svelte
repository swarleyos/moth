<script lang="ts">
  import Modal from "../components/Modal.svelte";
  import { app } from "../stores/app.svelte";
  import { backend, type Addon } from "../stores/backend";
  import { PERMISSIONS } from "./permissions";

  let { addon, onclose, onupdate }: { addon: Addon; onclose: () => void; onupdate: () => void } = $props();

  let confirmingRemoval = $state(false);

  async function remove() {
    if (!confirmingRemoval) {
      confirmingRemoval = true;
      return;
    }
    // Once it is removed, `addon` is empty.
    const { id, name } = addon;
    if (await app.changeAddons(() => backend.removeAddon(id))) {
      app.notify("info", `${name} was removed`);
      onclose();
    }
  }
</script>

<Modal label={addon.name} context="dialog" {onclose}>
  <h1>{addon.name} {addon.version}</h1>
  <p>{addon.description}</p>
  <p class="muted">
    {addon.id}, by {addon.author}.
    {#if addon.signature.state === "none"}
      It is not signed, so MOTH cannot tell who made it.
    {:else if addon.signature.state === "valid" && addon.signature.official}
      Its signature shows that it comes from the MOTH project.
    {/if}
  </p>
  {#if addon.signature.state === "broken"}
    <p class="problem">Its files have changed since its author signed them.</p>
  {:else if addon.signature.state === "valid" && !addon.signature.official}
    <p class="muted">
      Signed with the key <span class="selectable">{addon.signature.key}</span>. MOTH can tell whether an update comes
      from the same author, but not who that is.
    </p>
  {/if}
  {#if addon.source}
    <p class="muted selectable">Downloaded from {addon.source}</p>
  {/if}
  {#if addon.enabled && addon.problem}
    <p class="problem">It cannot run: {addon.problem}.</p>
  {/if}

  <h2>Permissions</h2>
  {#each addon.permissions as permission (permission)}
    <label>
      <input
        type="checkbox"
        checked={addon.granted.includes(permission)}
        onchange={(event) => {
          const allowed = event.currentTarget.checked;
          void app.changeAddons(() => backend.setAddonPermission(addon.id, permission, allowed));
        }}
      />
      <span>{PERMISSIONS[permission]} <span class="muted">{permission}</span></span>
    </label>
  {:else}
    <p class="muted">It asks for none.</p>
  {/each}
  <p class="muted">
    {addon.permissions.length > 0 ? "It may only do what you tick, and you can change this at any time. " : ""}Beyond
    that, addons cannot reach your files, the network or the terminal.
  </p>

  <div class="buttons">
    <!-- svelte-ignore a11y_autofocus -->
    <button autofocus onclick={() => app.changeAddons(() => backend.setAddonEnabled(addon.id, !addon.enabled))}>
      {addon.enabled ? "Turn off" : "Turn on"}
    </button>
    {#if addon.source}
      <button onclick={onupdate}>Update from git</button>
    {/if}
    <button onclick={remove} onblur={() => (confirmingRemoval = false)}>
      {confirmingRemoval ? "Press again to delete it with its settings and data" : "Remove"}
    </button>
    <button onclick={onclose}>Close</button>
  </div>
</Modal>

<style>
  h2,
  p,
  label,
  .buttons {
    margin-top: var(--space-2);
  }

  h2 {
    margin-top: var(--space-4);
  }

  p,
  label {
    overflow-wrap: anywhere;
  }

  label {
    align-items: center;
    display: flex;
    gap: var(--space-2);
  }

  .problem {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
