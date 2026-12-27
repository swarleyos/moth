<script lang="ts">
  let { chords }: { chords: readonly string[] } = $props();

  const SYMBOLS: Record<string, string> = {
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
  };
  const show = (chord: string) => chord.replace(/Arrow(Up|Down|Left|Right)$/, (key) => SYMBOLS[key] ?? key);
</script>

{#each chords as chord (chord)}
  <kbd>{show(chord)}</kbd>
{/each}

<style>
  kbd {
    color: var(--accent);
    /* Lets several shortcuts wrap onto separate lines. */
    display: inline-block;
    font: inherit;
    white-space: nowrap;
  }

  kbd + kbd {
    margin-left: var(--space-3);
  }
</style>
