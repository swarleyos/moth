<script lang="ts">
  import { tick } from "svelte";

  import Section from "../components/Section.svelte";
  import { navigation } from "../navigation/navigation.svelte";
  import { app } from "../stores/app.svelte";
  import { backend } from "../stores/backend";
  import { customize, inOrder, profileTitle } from "./customize.svelte";
  import ItemList, { type Row } from "./ItemList.svelte";
  import NameForm from "./NameForm.svelte";
  import ThemeEditor from "./ThemeEditor.svelte";

  /** A question to answer before something is lost. */
  interface Question {
    section: "workspaces" | "themes" | "profiles" | "layout";
    text: string;
    yes: string;
    run: () => Promise<unknown>;
  }
  let question = $state.raw<Question | null>(null);
  let themeMessage = $state("");
  let noButton = $state<HTMLButtonElement>();
  let before: HTMLElement | null = null;

  async function ask(wanted: Question) {
    before = document.activeElement as HTMLElement | null;
    question = wanted;
    await tick();
    noButton?.focus();
  }

  async function answer(yes: boolean) {
    const { run, section } = question!;
    if (yes) await run();
    question = null;
    await tick();
    const next = before?.isConnected ? before : document.querySelector<HTMLElement>(`#${section} [data-row][tabindex='0'], #${section} input`);
    next?.focus();
  }

  const workspaces = $derived(
    Object.entries(app.config.workspaces).map(([name, { tabs }]): Row => ({
      id: name,
      title: name,
      detail: name === customize.workspace ? "current" : `${tabs.length} ${tabs.length === 1 ? "tab" : "tabs"}`,
      current: name === customize.workspace,
      menu: [
        { label: "Open", run: () => customize.openWorkspace(name) },
        { label: "Save the open tabs and panels here", run: () => customize.saveWorkspace(name) },
        {
          label: "Delete",
          run: () =>
            ask({
              section: "workspaces",
              text: `Delete the workspace ${name}?`,
              yes: "Delete",
              run: () => customize.removeWorkspace(name),
            }),
        },
      ],
    })),
  );

  async function saveNew(name: string) {
    if (!Object.hasOwn(app.config.workspaces, name)) return customize.saveWorkspace(name);
    await ask({
      section: "workspaces",
      text: `There already is a workspace called ${name}. Save over it?`,
      yes: "Save over it",
      run: () => customize.saveWorkspace(name),
    });
    return false;
  }

  const useTheme = (id: string) => app.setSetting("interface.theme", id);
  const themes = $derived(
    app.themes.map((theme): Row => {
      const { id, name } = theme;
      const own = [
        {
          label: "Delete",
          run: () =>
            ask({
              section: "themes",
              text: `Delete the theme ${name}? This cannot be undone.`,
              yes: "Delete",
              run: async () => {
                customize.editingTheme = false;
                await app.changeThemes(() => backend.removeTheme(id));
                if (app.config.settings.interface.theme === id) await useTheme(app.themes[0]!.id);
              },
            }),
        },
      ];
      return {
        id,
        title: name,
        detail: id === app.theme.id ? "current" : theme.built_in ? "comes with MOTH" : "",
        current: id === app.theme.id,
        menu: [
          { label: "Use", run: () => useTheme(id) },
          { label: theme.built_in ? "Edit a copy" : "Edit", run: () => customize.editTheme(id) },
          { label: "Export", run: () => exportTheme(id) },
          ...(theme.built_in ? [] : own),
        ],
      };
    }),
  );

  async function exportTheme(id: string) {
    try {
      themeMessage = `Exported to ${await backend.exportTheme(id)}`;
    } catch (error) {
      themeMessage = `Not exported: ${error}`;
    }
  }

  async function importTheme(from: string, replace = false): Promise<boolean> {
    themeMessage = "";
    try {
      const { outcome, themes } = await backend.importTheme(from, replace);
      if (outcome.result === "exists") {
        await ask({
          section: "themes",
          text: `You already have a theme called ${outcome.name}. Replace it?`,
          yes: "Replace",
          run: () => importTheme(from, true),
        });
        return false;
      }
      app.setThemes(themes);
      await useTheme(outcome.id);
      themeMessage = `Imported ${app.theme.name}`;
      return true;
    } catch (error) {
      themeMessage = `Not imported: ${error}`;
      return false;
    }
  }

  const profiles = $derived(
    ["", ...app.config.profiles].map((name): Row => ({
      id: name,
      title: profileTitle(name),
      detail: name === app.config.profile ? "current" : "",
      current: name === app.config.profile,
      menu: [
        { label: "Use", run: () => customize.switchProfile(name) },
        ...(name === "" || name === app.config.profile
          ? []
          : [
              {
                label: "Delete",
                run: () =>
                  ask({
                    section: "profiles",
                    text: `Delete the profile ${name}, with its settings, shortcuts and workspaces? This cannot be undone.`,
                    yes: "Delete",
                    run: () => customize.removeProfile(name),
                  }),
              },
            ]),
      ],
    })),
  );

  const hidden = $derived(app.config.layout.sidebar.hidden);
  const ordered = $derived(inOrder(navigation.views, app.config.layout.sidebar.order));
  const toggleView = (id: string) =>
    app.setLayout("sidebar.hidden", () => (hidden.includes(id) ? hidden.filter((other) => other !== id) : [...hidden, id]));
  const sidebar = $derived(
    ordered.map(({ id, title }): Row => ({
      id,
      title,
      detail: hidden.includes(id) ? "hidden" : "shown",
      menu: [
        { label: hidden.includes(id) ? "Show" : "Hide", run: () => toggleView(id) },
        { label: "Move up", run: () => customize.stepView(id, -1, true) },
        { label: "Move down", run: () => customize.stepView(id, 1, true) },
      ],
    })),
  );
</script>

{#snippet confirm(section: Question["section"])}
  <div role="status">
    {#if question?.section === section}
      <p>{question.text}</p>
      <button bind:this={noButton} onclick={() => answer(false)}>Cancel</button>
      <button onclick={() => answer(true)}>{question.yes}</button>
    {/if}
  </div>
{/snippet}

<h1>Personalisation</h1>
<button class="back" onclick={() => navigation.open("settings")}>← Settings</button>
<p class="muted">Press Enter on something to use it. Its ⋯ menu has the rest.</p>

<div class="sections">
<Section id="workspaces" title="Workspaces" summary="Sets of tabs and panels">
  <p class="muted">Open tabs, and which panels show where. Programs in terminals are not part of it.</p>
  <ItemList label="Workspaces" rows={workspaces} onopen={(name) => customize.openWorkspace(name)} />
  {@render confirm("workspaces")}
  <NameForm id="new-workspace" label="Save what is open now as" button="Save" onsubmit={saveNew} />
</Section>

<Section id="themes" title="Themes" summary={app.theme.name}>
  <ItemList label="Themes" rows={themes} onopen={useTheme} />
  {@render confirm("themes")}
  {#if customize.editingTheme && !app.theme.built_in}
    {#key app.theme.id}<ThemeEditor />{/key}
  {:else}
    <button class="edit" onclick={() => customize.editTheme()}>
      {app.theme.built_in ? `Edit a copy of ${app.theme.name}` : `Edit ${app.theme.name}`}
    </button>
  {/if}
  <NameForm
    id="import-theme"
    label="Import a theme"
    button="Import"
    placeholder="Full path of a .zip file or folder"
    onsubmit={importTheme}
  />
  <p class="selectable" role="status">{themeMessage}</p>
</Section>

<Section id="profiles" title="Profiles" summary={profileTitle(app.config.profile)}>
  <p class="muted">Each has its own settings, layout, shortcuts and workspaces. Addons and themes are the same in all.</p>
  <ItemList label="Profiles" rows={profiles} onopen={(name) => customize.switchProfile(name)} />
  {@render confirm("profiles")}
  <NameForm id="new-profile" label="Copy this profile as" button="Create" onsubmit={customize.createProfile} />
</Section>

<Section id="layout" title="Sidebar and layout" summary="What is listed, and in which order">
  <p class="muted">You can also drag views in the sidebar itself. Hidden ones still open from Home, the command palette and their shortcuts.</p>
  <ItemList label="Views in the sidebar" rows={sidebar} onopen={toggleView} />
  {@render confirm("layout")}
  <button
    class="edit"
    onclick={() =>
      ask({
        section: "layout",
        text: "Put the sidebar, panels and status bar back as they were at first?",
        yes: "Reset",
        run: customize.resetLayout,
      })}>Reset the whole layout</button
  >
</Section>
</div>

<style>
  .sections {
    border-top: var(--border-width) solid var(--border);
    margin-top: var(--space-3);
    max-width: 76ch;
  }

  .back {
    background: none;
    border: 0;
    color: var(--accent);
    margin: var(--space-1) 0;
    padding: 0;
  }

  .edit,
  [role="status"] {
    margin-top: var(--space-2);
  }

  [role="status"]:empty {
    display: none;
  }
</style>
