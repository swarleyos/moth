<script lang="ts">
  import { untrack } from "svelte";

  import { keyboard } from "../keybinds/keyboard.svelte";
  import { app } from "../stores/app.svelte";
  import { terminalColors } from "./look";
  import { terminalOptions } from "./session.svelte";
  import { terminals } from "./terminals.svelte";

  const label = (text: string, action: string) => {
    const hint = keyboard.hint(action);
    return hint ? `${text} (${hint})` : text;
  };

  $effect(() => untrack(() => terminals.ensureOne()));

  $effect(() => {
    const options = terminalOptions();
    for (const session of terminals.list) session.setOptions(options);
  });

  let strip: HTMLElement;
  $effect(() => {
    void terminals.active;
    strip.querySelector(".active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
</script>

<section
  data-region="terminal"
  data-context="panel"
  tabindex="-1"
  aria-label="Terminal"
  onfocus={() => terminals.active?.focus()}
>
  <div class="strip">
    <ul aria-label="Terminals" bind:this={strip}>
      {#each terminals.list as session (session.key)}
        {const active = $derived(session === terminals.active)}
        <li class={{ active }}>
          <button
            class="name"
            aria-current={active ? "true" : undefined}
            title={session.title}
            onclick={() => terminals.select(session)}
            onauxclick={(event) => event.button === 1 && terminals.close(session)}
          >
            {session.title}{session.state === "ended" ? " (ended)" : ""}
          </button>
          <button
            class="close"
            tabindex="-1"
            aria-label="Close {session.title}"
            title={active ? label("Close terminal", "terminal.close") : "Close terminal"}
            onclick={() => terminals.close(session)}>×</button
          >
        </li>
      {/each}
    </ul>
    <button aria-label="New terminal" title={label("New terminal", "terminal.new")} onclick={() => terminals.create()}
      >+</button
    >
  </div>
  <div class="screens" data-context="terminal" style:background={terminalColors(app.theme).background}>
    {#each terminals.list as session (session.key)}
      <div class="screen" hidden={session !== terminals.active} {@attach session.attach}></div>
    {/each}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    outline: none;
  }

  .strip {
    border-bottom: var(--border-width) solid var(--border);
    display: flex;
    flex: none;
    padding: 0 var(--space-2);
  }

  .strip button {
    background: none;
    border: 0;
  }

  ul {
    display: flex;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  li {
    color: var(--foreground-muted);
    display: flex;
    flex: none;
  }

  .active {
    background: var(--tab-active-background);
    color: var(--foreground-strong);
  }

  .name {
    max-width: 28ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .strip .close {
    color: var(--foreground-muted);
    padding-left: 0;
  }

  /* The screens are out of the flow, so a terminal's own size never changes the panel's. */
  .screens {
    flex: 1;
    min-height: 0;
    position: relative;
  }

  .screens:focus-within {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .screen {
    inset: var(--space-1) var(--space-2);
    overflow: hidden;
    position: absolute;
  }

  /* xterm.js paints this black, which would show around the edges. */
  .screen :global(.xterm .xterm-viewport) {
    background: none;
  }

  .screen :global(.terminal-host) {
    height: 100%;
    width: 100%;
  }
</style>
