<script lang="ts">
  import Section from "../components/Section.svelte";
  import ViewList from "../components/ViewList.svelte";
  import { VIEWS } from "../navigation/views";
  import { allFields, fieldElementId, type Field } from "./settings";

  const fields = $derived(allFields());
  const sections = $derived([...new Set(fields.map((field) => field.section))]);

  /** Settings that need a page of their own. */
  const pages = ["customize", "keybinds", "addons"].flatMap((id) => VIEWS.filter((view) => view.id === id));

  /** Saves text. If MOTH refuses it, the saved value comes back. */
  async function saveText(input: HTMLInputElement, field: Extract<Field, { kind: "text" }>) {
    await field.set(input.value);
    input.value = field.get();
  }

  /** Saves a number. Anything else puts the saved value back in the field. */
  async function saveNumber(input: HTMLInputElement, field: Extract<Field, { kind: "number" }>) {
    if (input.value !== "" && Number.isFinite(input.valueAsNumber)) {
      const { min, max } = field.limits();
      await field.set(Math.min(Math.max(Math.round(input.valueAsNumber), min), max));
    }
    input.value = String(field.get());
  }
</script>

<h1>Settings</h1>
<p class="muted">Changes are saved as you make them.</p>

<ViewList views={pages} />

{#each sections as section (section)}
  <Section id="settings {section}" title={section}>
    <div class="fields">
      {#each fields.filter((field) => field.section === section) as field (field.id)}
        <label for={fieldElementId(field)}>{field.label}</label>
        {#if field.kind === "toggle"}
          <input
            id={fieldElementId(field)}
            type="checkbox"
            checked={field.get()}
            onchange={(event) => field.set(event.currentTarget.checked)}
          />
        {:else if field.kind === "choice"}
          <select
            id={fieldElementId(field)}
            value={field.get()}
            onchange={(event) => field.set(event.currentTarget.value)}
          >
            {#each field.options() as option (option.value)}
              <option value={option.value}>{option.label}</option>
            {/each}
          </select>
        {:else if field.kind === "number"}
          <input
            id={fieldElementId(field)}
            type="number"
            min={field.limits().min}
            max={field.limits().max}
            step={field.step}
            value={field.get()}
            onchange={(event) => saveNumber(event.currentTarget, field)}
          />
        {:else}
          <input
            id={fieldElementId(field)}
            type="text"
            placeholder={field.placeholder}
            spellcheck="false"
            value={field.get()}
            onchange={(event) => saveText(event.currentTarget, field)}
          />
        {/if}
      {/each}
    </div>
  </Section>
{/each}

<style>
  .fields {
    align-items: center;
    display: grid;
    gap: var(--space-2) var(--space-4);
    grid-template-columns: 26ch minmax(0, 32ch);
  }
</style>
