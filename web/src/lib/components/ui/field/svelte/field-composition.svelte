<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import type { FieldProps } from '../index.ts'
  import { Field } from './ark/index.ts'

  let { label, labelEnd, helperText, errorText, children, parts = {} }: FieldProps = $props()
</script>

{#snippet fieldLabel()}
  <Field.Label {...parts.label}>
    {@render label()}
    <Field.RequiredIndicator {...parts.requiredIndicator} />
  </Field.Label>
{/snippet}

<Field.Root {...parts.root}>
  {#if labelEnd}
    <div data-scope="field" data-part="label-row" class="spark-field-label-row">
      {@render fieldLabel()}
      {@render labelEnd()}
    </div>
  {:else}
    {@render fieldLabel()}
  {/if}
  {@render children()}
  {#if helperText}
    <Field.HelperText {...parts.helperText}>{@render helperText()}</Field.HelperText>
  {/if}
  {#if errorText}
    <Field.ErrorText {...parts.errorText}>{@render errorText()}</Field.ErrorText>
  {/if}
</Field.Root>
