<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import type { CheckboxProps } from '../index.ts'
  import { Checkbox } from './ark/index.ts'

  let { label, indicator, indeterminateIndicator, parts = {} }: CheckboxProps = $props()
</script>

<Checkbox.Root {...parts.root}>
  <Checkbox.Control {...parts.control}>
    <Checkbox.Indicator aria-hidden="true" {...parts.indicator}>{#if indicator}{@render indicator()}{:else}✓{/if}</Checkbox.Indicator>
    <Checkbox.Indicator aria-hidden="true" {...parts.indeterminateIndicator} indeterminate>{#if indeterminateIndicator}{@render indeterminateIndicator()}{:else}−{/if}</Checkbox.Indicator>
  </Checkbox.Control>
  <Checkbox.Label {...parts.label}>{@render label()}</Checkbox.Label>
  <Checkbox.HiddenInput {...parts.hiddenInput} />
</Checkbox.Root>
