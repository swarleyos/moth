<script lang="ts">
  import { backend } from "../stores/backend";

  /** What is going on, or how it ended. */
  let message = $state("");
  let failed = $state(false);
  let busy = $state(false);
  let version = $state<string | null>(null);

  async function run(doing: string, work: () => Promise<string>) {
    if (busy) return;
    busy = true;
    failed = false;
    message = doing;
    try {
      message = await work();
    } catch (reason) {
      failed = true;
      message = String(reason);
    } finally {
      busy = false;
    }
  }

  const check = () =>
    run("Looking for a new version…", async () => {
      version = null;
      version = await backend.checkForUpdate();
      return version ? `Version ${version} is available.` : "You have the newest version.";
    });

  const install = () =>
    run(`Downloading version ${version}…`, async () => {
      const done = await backend.installUpdate();
      version = null;
      if (done.result === "saved") return `Saved. To install it, run: sudo apt install "${done.path}"`;
      return done.result === "restart" ? "Installed. It starts the next time you open MOTH." : "Closing MOTH…";
    });
</script>

<div class="updates">
  <button onclick={check}>Check for updates</button>
  {#if version}
    <button onclick={install}>Install {version}</button>
  {/if}
  <span role="status" class={{ selectable: true, problem: failed }}>{message}</span>
</div>
<p class="muted">
  MOTH only looks for a new version when you press the button.
  {#if version}Installing it closes MOTH, and ends the programs in its terminals.{/if}
</p>

<style>
  .updates {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  p {
    margin: var(--space-2) 0 var(--space-4);
  }

  .problem {
    color: var(--danger);
  }
</style>
