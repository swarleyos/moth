<script lang="ts">
  import { app } from "../stores/app.svelte";
  import Updates from "./Updates.svelte";
</script>

<h1>About</h1>
<dl class="selectable">
  <dt>Version</dt>
  <dd>{app.version}</dd>
  <dt>Configuration</dt>
  <dd>{app.paths.config}</dd>
  <dt>Themes</dt>
  <dd>{app.paths.themes}</dd>
  <dt>Addons</dt>
  <dd>{app.paths.addons}</dd>
  <dt>Logs</dt>
  <dd>{app.paths.logs}</dd>
</dl>
{#if app.canUpdate}
  <Updates />
{/if}
<p>MOTH has no accounts and no telemetry. Logs stay on this computer.</p>

<style>
  dl {
    display: grid;
    gap: var(--space-1) var(--space-4);
    grid-template-columns: max-content 1fr;
    margin: var(--space-4) 0;
  }

  dt {
    color: var(--foreground-muted);
  }
</style>
