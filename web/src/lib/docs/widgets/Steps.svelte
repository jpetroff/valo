<!-- Numbered steps: put <Step title="…"> elements inside. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  let { children }: { children: Snippet } = $props()
</script>

<ol class="steps !list-none !pl-0">
  {@render children()}
</ol>

<style>
  .steps {
    counter-reset: step;
  }
  .steps :global(> li) {
    counter-increment: step;
    position: relative;
    padding-left: 2.75rem;
    padding-bottom: 1.25rem;
    margin-top: 0 !important;
  }
  .steps :global(> li::before) {
    content: counter(step);
    position: absolute;
    left: 0;
    top: 0;
    width: 1.9rem;
    height: 1.9rem;
    border-radius: 999px;
    display: grid;
    place-items: center;
    font-size: 0.85rem;
    font-weight: 600;
    background: var(--color-background-layer-2);
    border: 1px solid var(--color-border-control);
  }
  .steps :global(> li:not(:last-child)::after) {
    content: '';
    position: absolute;
    left: 0.95rem;
    top: 2.2rem;
    bottom: 0.3rem;
    border-left: 1px solid var(--color-border-control);
  }
</style>
