<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface ListboxEmptyBaseProps extends PolymorphicProps<'div'>, RefAttribute {}
  export interface ListboxEmptyProps extends Assign<HTMLProps<'div'>, ListboxEmptyBaseProps> {}
</script>

<script lang="ts">
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { listboxAnatomy } from "./listbox.anatomy.ts";
  import { useListboxContext } from "./use-listbox-context.ts";

  const parts = listboxAnatomy.build()

  let { ref = $bindable(null), ...props }: ListboxEmptyProps = $props()

  const listbox = useListboxContext()
  const isEmpty = $derived(listbox().collection.size === 0)
</script>

{#if isEmpty}
  <Ark as="div" bind:ref {...parts.empty.attrs} {...props} role="presentation" />
{/if}
