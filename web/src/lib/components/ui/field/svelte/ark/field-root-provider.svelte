<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
  import type { UseFieldReturn } from "./use-field.svelte.ts";

  export interface FieldRootProviderBaseProps extends PolymorphicProps<'div'> {
    value: UseFieldReturn
  }
  export interface FieldRootProviderProps extends Assign<HTMLProps<'div'>, FieldRootProviderBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { FieldProvider } from "./use-field-context.ts";

  const { value, ...props }: FieldRootProviderProps = $props()

  const mergedProps = $derived(mergeProps({ class: 'spark-field-root' }, value().getRootProps(), props))

  FieldProvider(() => value())
</script>

<Ark as="div" {...mergedProps} />
