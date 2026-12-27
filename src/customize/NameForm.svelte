<script lang="ts">
  interface Props {
    id: string;
    label: string;
    button: string;
    placeholder?: string;
    /** Resolves with whether it worked, and then the field is emptied. */
    onsubmit: (text: string) => Promise<boolean>;
  }
  let { id, label, button, placeholder, onsubmit }: Props = $props();
  let text = $state("");
</script>

<form
  onsubmit={async (event) => {
    event.preventDefault();
    if (text.trim() && (await onsubmit(text.trim()))) text = "";
  }}
>
  <label for={id}>{label}</label>
  <input {id} type="text" spellcheck="false" autocomplete="off" {placeholder} bind:value={text} />
  <button disabled={!text.trim()}>{button}</button>
</form>

<style>
  form {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  input {
    flex: 0 1 36ch;
    min-width: 0;
  }
</style>
