<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import type { ButtonProps } from '../index.ts'
  import Button from './button.svelte'

  let { children, icon, endIcon, parts = {} }: ButtonProps = $props()
  const iconOnly = $derived(!children && (!!icon || !!endIcon))
</script>

<Button data-icon-only={iconOnly ? '' : undefined} {...parts.button}>
  {#if icon}<span data-slot="icon" aria-hidden="true">{@render icon()}</span>{/if}
  {@render children?.()}
  {#if endIcon}<span data-slot="icon" aria-hidden="true">{@render endIcon()}</span>{/if}
</Button>
