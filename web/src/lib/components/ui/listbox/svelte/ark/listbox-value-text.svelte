<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";

  export interface ListboxValueTextBaseProps extends PolymorphicProps<'span'> {
    /**
     * Text to display when no value is selected.
     */
    placeholder?: string
  }
  export interface ListboxValueTextProps extends Assign<HTMLProps<'span'>, ListboxValueTextBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useListboxContext } from "./use-listbox-context.ts";

  const { children, placeholder, ...localProps }: ListboxValueTextProps = $props()

  const listbox = useListboxContext()
  const mergedProps = $derived(mergeProps(listbox().getValueTextProps(), localProps))
</script>

<Ark as="span" {...mergedProps}>
  {#if children}
    {@render children()}
  {:else}
    {listbox().valueAsString || placeholder}
  {/if}
</Ark>
