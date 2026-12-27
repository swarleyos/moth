<script lang="ts">
  import { keyboard } from "../keybinds/keyboard.svelte";
  import { navigation } from "../navigation/navigation.svelte";
  import WindowButtons from "./WindowButtons.svelte";

  const label = (text: string, action: string) => {
    const hint = keyboard.hint(action);
    return hint ? `${text} (${hint})` : text;
  };

  let strip: HTMLElement;
  $effect(() => {
    void navigation.activeId;
    void navigation.tabs;
    strip.querySelector(".active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
</script>

<!-- Also the window's title bar: everything but its buttons drags the window. -->
<header data-tauri-drag-region="deep">
  <strong>MOTH</strong>
  <button
    aria-label="Go back"
    title={label("Go back", "navigation.back")}
    disabled={!navigation.canGoBack}
    onclick={navigation.back}>←</button
  >
  <button
    aria-label="Go forward"
    title={label("Go forward", "navigation.forward")}
    disabled={!navigation.canGoForward}
    onclick={navigation.forward}>→</button
  >
  <ul aria-label="Tabs" bind:this={strip}>
    {#each navigation.tabs as { id, view } (id)}
      {const active = $derived(id === navigation.activeId)}
      <li class={{ active }}>
        <button
          aria-current={active ? "true" : undefined}
          onclick={() => navigation.selectTab(id)}
          onauxclick={(event) => event.button === 1 && navigation.closeTab(id)}>{view.title}</button
        >
        <button
          class="close"
          tabindex="-1"
          aria-label="Close {view.title}"
          title={active ? label("Close tab", "tab.close") : "Close tab"}
          onclick={() => navigation.closeTab(id)}>×</button
        >
      </li>
    {/each}
  </ul>
  <button aria-label="New tab" title={label("New tab", "tab.new")} onclick={navigation.newTab}>+</button>
  <div class="drag-area"></div>
  <WindowButtons />
</header>

<style>
  header {
    align-items: center;
    background: var(--top-bar-background);
    border-bottom: var(--border-width) solid var(--border);
    display: flex;
    gap: var(--space-1);
    padding-left: var(--space-3);
  }

  /* However many tabs there are, some of the bar is left to drag. */
  .drag-area {
    align-self: stretch;
    flex: 1 0 3rem;
  }

  strong {
    color: var(--accent);
    letter-spacing: 0.1em;
    margin-right: var(--space-2);
  }

  button {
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
    border-right: var(--border-width) solid var(--border);
    color: var(--foreground-muted);
    display: flex;
    flex: none;
  }

  li:first-child {
    border-left: var(--border-width) solid var(--border);
  }

  .active {
    background: var(--tab-active-background);
    color: var(--foreground-strong);
  }

  .close {
    color: var(--foreground-muted);
    padding-left: 0;
  }
</style>
