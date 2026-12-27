<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import IconMinus from '@tabler/icons-svelte-runes/icons/minus'
  import type { CheckboxProps } from '../index.ts'
  import { Checkbox } from './ark/index.ts'

  let { children, indicator, indeterminateIndicator, parts = {} }: CheckboxProps = $props()
</script>

<Checkbox.Root {...parts.root}>
  <!-- Icon-sized footprint around the box; the theme's shared checkmark draws both. -->
  <span data-slot="checkmark">
    <Checkbox.Control {...parts.control}>
      <Checkbox.Indicator aria-hidden="true" {...parts.indicator}>{#if indicator}{@render indicator()}{:else}<IconCheck />{/if}</Checkbox.Indicator>
      <Checkbox.Indicator aria-hidden="true" {...parts.indeterminateIndicator} indeterminate>{#if indeterminateIndicator}{@render indeterminateIndicator()}{:else}<IconMinus />{/if}</Checkbox.Indicator>
    </Checkbox.Control>
  </span>
  {#if children}<Checkbox.Label {...parts.label}>{@render children()}</Checkbox.Label>{/if}
  <Checkbox.HiddenInput {...parts.hiddenInput} />
</Checkbox.Root>
