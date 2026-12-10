<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface FieldSelectBaseProps extends PolymorphicProps<'select'>, RefAttribute {}
  export interface FieldSelectProps extends Assign<HTMLProps<'select'>, FieldSelectBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useFieldContext } from "./use-field-context.ts";

  let { ref = $bindable(null), value = $bindable(), multiple, ...props }: FieldSelectProps = $props()

  const field = useFieldContext()

  const nativeSelectProps: HTMLProps<'select'> = $derived({
    value,
    multiple,
    oninput(e) {
      value = multiple
        ? Array.from(e.currentTarget.selectedOptions).map((option) => option.value)
        : e.currentTarget.value
    },
  })

  const mergedProps = $derived(mergeProps({ class: 'spark-field-select' }, field?.()?.getSelectProps() ?? {}, nativeSelectProps, props))
</script>

<Ark as="select" bind:ref {...mergedProps} />
