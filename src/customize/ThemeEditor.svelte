<script lang="ts">
  import Section from "../components/Section.svelte";
  import { app } from "../stores/app.svelte";
  import type { Theme } from "../stores/backend";
  import { contrast, splitColor } from "./colors";
  import { customize } from "./customize.svelte";

  type Group = "colors" | "terminal";

  const LABELS: Record<string, string> = {
    background: "Window",
    background_raised: "Fields and dialogs",
    background_hover: "Under the mouse",
    background_selected: "Selected item",
    foreground: "Text",
    foreground_strong: "Strong text",
    foreground_muted: "Secondary text",
    border: "Lines",
    accent: "Accent",
    danger: "Problems",
    focus: "Focus outline",
    top_bar_background: "Top bar",
    status_bar_background: "Status bar",
    tab_active_background: "Open tab",
  };
  const NUMBERS = [
    { group: "components", key: "spacing", label: "Spacing", min: 0.5, max: 2, step: 0.1 },
    { group: "components", key: "border_width", label: "Line width", min: 0, max: 4, step: 0.5 },
    { group: "components", key: "border_radius", label: "Rounded corners", min: 0, max: 16, step: 1 },
    { group: "components", key: "focus_width", label: "Focus outline width", min: 1, max: 4, step: 0.5 },
    { group: "typography", key: "line_height", label: "Line height", min: 1, max: 2.5, step: 0.1 },
  ] as const;

  /** The colours that must be easy to read, each on the other. */
  const PAIRS = [
    ["foreground", "background", 4.5],
    ["foreground", "background_raised", 4.5],
    ["foreground_muted", "background", 3],
    ["accent", "background", 3],
    ["danger", "background", 3],
    ["foreground_strong", "background_selected", 4.5],
  ] as const;

  const theme = $derived(app.theme);
  let past = $state.raw<readonly Theme[]>([]);
  /** The theme before the colour that is being picked. */
  let picking: Theme | null = null;

  const hardToRead = $derived(
    PAIRS.filter(([text, back, least]) => contrast(theme.colors[text]!, theme.colors[back]!) < least),
  );

  async function save(change: (theme: Theme) => Theme) {
    const old = picking ?? theme;
    picking = null;
    // At once, so that Undo right after a change goes back that change.
    past = [...past, old];
    if (!(await app.saveTheme(change(old)))) past = past.filter((theme) => theme !== old);
  }

  const withColor = (old: Theme, group: Group, key: string, color: string): Theme => ({
    ...old,
    [group]: { ...old[group], [key]: color },
  });

  function preview(group: Group, key: string, color: string) {
    picking ??= theme;
    app.previewTheme(withColor(picking, group, key, color));
  }

  async function undo() {
    const last = past.at(-1);
    if (!last) return;
    picking = null;
    past = past.slice(0, -1);
    if (!(await app.saveTheme(last))) past = [...past, last];
  }

  // Closing the editor while picking leaves the saved colours.
  $effect(() => () => app.previewTheme(null));

  const terminalLabel = (key: string) => (key.charAt(0).toUpperCase() + key.slice(1)).replace("_", " ");
</script>

{#snippet colorField(group: Group, key: string, label: string, color: string)}
  {const { solid, alpha } = $derived(splitColor(color))}
  <span id="label-{group}-{key}">{label}</span>
  <input
    type="color"
    aria-labelledby="label-{group}-{key}"
    data-color="{group}.{key}"
    value={solid}
    oninput={(event) => preview(group, key, event.currentTarget.value + alpha)}
    onchange={(event) => save((old) => withColor(old, group, key, event.currentTarget.value + alpha))}
  />
  <input
    type="text"
    spellcheck="false"
    aria-labelledby="label-{group}-{key}"
    data-hex="{group}.{key}"
    value={color}
    onchange={async (event) => {
      const field = event.currentTarget;
      await save((old) => withColor(old, group, key, field.value.trim()));
      field.value = theme[group][key as keyof Theme[Group]] ?? "";
    }}
  />
{/snippet}

<div class="editor" role="group" aria-label="Theme editor">
  <div class="fields">
    <label for="theme-name">Name</label>
    <input
      id="theme-name"
      class="wide"
      type="text"
      spellcheck="false"
      value={theme.name}
      onchange={async (event) => {
        const field = event.currentTarget;
        await save((old) => ({ ...old, name: field.value.trim() }));
        field.value = theme.name;
      }}
    />
    <label for="theme-appearance">Scroll bars and lists</label>
    <select
      id="theme-appearance"
      class="wide"
      value={theme.appearance}
      onchange={(event) => save((old) => ({ ...old, appearance: event.currentTarget.value as Theme["appearance"] }))}
    >
      <option value="dark">Dark</option>
      <option value="light">Light</option>
    </select>
  </div>

  {#if hardToRead.length > 0}
    <p class="warning" role="status">
      Hard to read: {hardToRead
        .map(([text, back]) => `${LABELS[text]!.toLowerCase()} on ${LABELS[back]!.toLowerCase()}`)
        .join(", ")}.
    </p>
  {/if}

  <Section id="theme-colours" title="Colours" nested>
  <div class="fields">
    {#each Object.entries(theme.colors) as [key, color] (key)}
      {@render colorField("colors", key, LABELS[key] ?? key, color)}
    {/each}
  </div>
  </Section>
  <Section id="theme-shape" title="Shape and text" nested>
  <div class="fields">
    <label for="theme-fonts">Fonts, best first</label>
    <input
      id="theme-fonts"
      class="wide"
      type="text"
      spellcheck="false"
      value={theme.typography.font_families.join(", ")}
      onchange={async (event) => {
        const field = event.currentTarget;
        const names = field.value.split(",").map((name) => name.trim()).filter(Boolean);
        if (names.length > 0) await save((old) => ({ ...old, typography: { ...old.typography, font_families: names } }));
        field.value = theme.typography.font_families.join(", ");
      }}
    />
    {#each NUMBERS as { group, key, label, min, max, step } (key)}
      {const value = $derived((theme[group] as Record<string, unknown>)[key] as number)}
      <label for="theme-{key}">{label}</label>
      <input
        id="theme-{key}"
        class="wide"
        type="number"
        {min}
        {max}
        {step}
        {value}
        onchange={async (event) => {
          const field = event.currentTarget;
          const wanted = Math.min(Math.max(field.valueAsNumber, min), max);
          if (Number.isFinite(wanted)) await save((old) => ({ ...old, [group]: { ...old[group], [key]: wanted } }));
          field.value = String((theme[group] as Record<string, unknown>)[key]);
        }}
      />
    {/each}
  </div>
  </Section>
  <Section id="theme-terminal" title="Terminal colours" nested>
    <div class="fields">
      {#each Object.entries(theme.terminal) as [key, color] (key)}
        {#if color}{@render colorField("terminal", key, terminalLabel(key), color)}{/if}
      {/each}
    </div>
  </Section>

  <div class="buttons">
    <button disabled={past.length === 0} onclick={undo}>Undo</button>
    <button onclick={() => (customize.editingTheme = false)}>Done</button>
  </div>
  <p class="muted">Changes are saved as you make them.</p>
</div>

<style>
  .editor {
    border-left: 2px solid var(--accent);
    margin: var(--space-4) 0;
    padding-left: var(--space-3);
  }

  .warning,
  .buttons {
    margin-top: var(--space-4);
  }

  .fields {
    align-items: center;
    display: grid;
    gap: var(--space-1) var(--space-3);
    grid-template-columns: 24ch 6ch minmax(0, 16ch);
    margin-top: var(--space-2);
  }

  .wide {
    grid-column: 2 / -1;
  }

  input[type="color"] {
    height: calc(1lh + 2 * var(--space-1));
    padding: 2px;
    width: 100%;
  }

  .warning {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    gap: var(--space-2);
  }
</style>
