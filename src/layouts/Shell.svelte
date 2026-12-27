<script lang="ts">
  import { tick, type Component } from "svelte";

  import AddonBar from "../addons/AddonBar.svelte";
  import { addons, viewId } from "../addons/addons.svelte";
  import AddonView from "../addons/AddonView.svelte";
  import { globalShortcuts, registerShortcuts } from "../addons/shortcuts";
  import Problems from "../components/Problems.svelte";
  import CustomizeView from "../customize/CustomizeView.svelte";
  import { keyboard } from "../keybinds/keyboard.svelte";
  import { focusRegion } from "../navigation/focus";
  import { navigation } from "../navigation/navigation.svelte";
  import type { ViewId } from "../navigation/views";
  import CommandPalette from "../palette/CommandPalette.svelte";
  import { palette } from "../palette/palette.svelte";
  import { app } from "../stores/app.svelte";
  import TerminalPanel from "../terminal/TerminalPanel.svelte";
  import { themeVariables } from "../themes/variables";
  import AboutView from "../views/AboutView.svelte";
  import AddonsView from "../views/AddonsView.svelte";
  import HomeView from "../views/HomeView.svelte";
  import KeybindsView from "../views/KeybindsView.svelte";
  import SettingsView from "../views/SettingsView.svelte";
  import Panel from "./Panel.svelte";
  import { PANELS, type PanelId, type Position } from "./panels";
  import ShortcutsPanel from "./ShortcutsPanel.svelte";
  import Sidebar from "./Sidebar.svelte";
  import StatusBar from "./StatusBar.svelte";
  import TopBar from "./TopBar.svelte";

  const PANEL_COMPONENTS: Record<PanelId, Component> = {
    sidebar: Sidebar,
    terminal: TerminalPanel,
    shortcuts: ShortcutsPanel,
  };

  const VIEW_COMPONENTS: Record<ViewId, Component> = {
    home: HomeView,
    settings: SettingsView,
    keybinds: KeybindsView,
    addons: AddonsView,
    about: AboutView,
    customize: CustomizeView,
  };

  const text = $derived(app.config.settings.interface);
  const docked = $derived(
    PANELS.map((panel) => ({ panel, state: app.panel(panel.id) })).filter(({ state }) => state.visible),
  );
  const source = $derived(navigation.current.source);
  // As text, so that only a real change registers them again.
  const shortcuts = $derived(JSON.stringify(globalShortcuts()));
  const statusBar = $derived(app.config.layout.status_bar);
  const View = $derived(VIEW_COMPONENTS[navigation.current.id as ViewId]);

  $effect(() => registerShortcuts(JSON.parse(shortcuts)));

  $effect(() => {
    const root = document.documentElement.style;
    for (const [name, value] of Object.entries(themeVariables(app.theme))) root.setProperty(name, value);
    root.colorScheme = app.theme.appearance;
  });

  $effect(() => {
    const root = document.documentElement.style;
    root.fontSize = `${text.font_size}px`;
    // Setting the property directly means a name can never inject other CSS.
    const family = text.font_family.replace(/["\\]/g, "");
    if (family) root.setProperty("--font", `"${family}", var(--theme-font)`);
    else root.removeProperty("--font");
  });

  // Focus must never be lost when the element that held it goes away, such as
  // when the view changes or a panel is hidden or moved.
  $effect(() => {
    void navigation.activeId;
    void navigation.current;
    void docked;
    void addons.bars;
    void tick().then(() => {
      if (!document.activeElement || document.activeElement === document.body) {
        [keyboard.region, keyboard.homeRegion, "content"].some(focusRegion);
      }
      keyboard.updateContext();
    });
  });
</script>

<svelte:window onkeydown={keyboard.handleKeydown} onfocusin={keyboard.updateContext} />

{#snippet dock(position: Position)}
  {#each docked.filter(({ state }) => state.position === position) as { panel } (panel.id)}
    {const Content = $derived(PANEL_COMPONENTS[panel.id])}
    <Panel {panel}><Content /></Panel>
  {/each}
{/snippet}

<div class="shell">
  <TopBar />
  {#if statusBar.visible && statusBar.position === "top"}
    <StatusBar />
  {/if}
  <div class="middle">
    {@render dock("left")}
    <!-- Focusable so the keyboard can reach and scroll it. -->
    <main data-region="content" data-context="content" tabindex="-1" aria-label={navigation.current.title}>
      <Problems />
      {#key `${navigation.activeId} ${navigation.current.id}`}
        {#if source}
          <AddonView {...source} />
        {:else}
          <View />
        {/if}
      {/key}
    </main>
    {@render dock("right")}
  </div>
  {@render dock("bottom")}
  {#each addons.bars as { addon, tab } (viewId(addon.id, tab.id))}
    <AddonBar {addon} {tab} />
  {/each}
  {#if statusBar.visible && statusBar.position === "bottom"}
    <StatusBar />
  {/if}
  {#if app.notice}
    <p class={["notice", { error: app.notice.kind === "error" }]} role="status">{app.notice.text}</p>
  {/if}
</div>

{#if palette.open}
  <CommandPalette />
{/if}

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    user-select: none;
  }

  .middle {
    display: flex;
    flex: 1 0 8rem;
    min-height: 0;
  }

  main {
    flex: 1 0 12rem;
    min-width: 0;
    overflow: auto;
    padding: var(--space-6);
  }

  main:focus {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .notice {
    background: var(--background-raised);
    border: var(--border-width) solid var(--accent);
    bottom: 3rem;
    max-width: 60ch;
    padding: var(--space-2) var(--space-3);
    position: fixed;
    right: var(--space-4);
  }

  .notice.error {
    border-color: var(--danger);
  }
</style>
