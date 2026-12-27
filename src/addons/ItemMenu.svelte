<script lang="ts" generics="Entry extends { label: string }">
  import Modal from "../components/Modal.svelte";

  interface Props {
    title: string;
    entries: readonly Entry[];
    at: { x: number; y: number };
    onchoose: (entry: Entry) => void;
    onclose: () => void;
  }
  let { title, entries, at, onchoose, onclose }: Props = $props();
</script>

<Modal label={`Options for ${title}`} context="dialog" {at} {onclose}>
  <ul data-list data-context="navigation">
    {#each entries as entry, i (i)}
      <li><button tabindex={i === 0 ? 0 : -1} onclick={() => onchoose(entry)}>{entry.label}</button></li>
    {/each}
  </ul>
</Modal>

<style>
  button {
    background: none;
    border: 0;
    overflow-wrap: anywhere;
    text-align: left;
    width: 100%;
  }
</style>
