<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import type { FieldProps } from '../index.ts'
  import { Field } from './ark/index.ts'

  let {
    label,
    helperText,
    errorText,
    startIcon,
    endIcon,
    endSlot,
    parts = {},
  }: FieldProps = $props()

  // Icons ignore pointer events, so clicks on them and on the padding land on the box.
  function focusControl(event: MouseEvent & { currentTarget: HTMLDivElement }) {
    parts.control?.onmousedown?.(event)
    if (event.defaultPrevented || event.target !== event.currentTarget) return
    const control = event.currentTarget.querySelector<HTMLElement>('input, textarea, select')
    if (!control || control.matches(':disabled')) return
    event.preventDefault()
    control.focus()
  }
</script>

<Field.Root {...parts.root}>
  <Field.Label {...parts.label}>
    {@render label()}
    <Field.RequiredIndicator {...parts.requiredIndicator} />
  </Field.Label>
  <div
    data-scope="field"
    data-part="control"
    {...parts.control}
    class={['spark-field-control', parts.control?.class]}
    onmousedown={focusControl}
  >
    {#if startIcon}<span data-slot="icon" aria-hidden="true">{@render startIcon()}</span>{/if}
    <Field.Input {...parts.input} />
    {#if endIcon}<span data-slot="icon" aria-hidden="true">{@render endIcon()}</span>{/if}
    {@render endSlot?.()}
  </div>
  {#if helperText}
    <Field.HelperText {...parts.helperText}>{@render helperText()}</Field.HelperText>
  {/if}
  {#if errorText}
    <Field.ErrorText {...parts.errorText}>{@render errorText()}</Field.ErrorText>
  {/if}
</Field.Root>
