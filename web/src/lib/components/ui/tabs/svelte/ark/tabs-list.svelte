<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface TabsListBaseProps extends PolymorphicProps<'div'>, RefAttribute {}
  export interface TabsListProps extends Assign<HTMLProps<'div'>, TabsListBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useTabsContext } from "./use-tabs-context.ts";

  let { ref = $bindable(null), ...props }: TabsListProps = $props()
  const tabs = useTabsContext()

  const mergedProps = $derived(mergeProps(tabs().getListProps(), props))
</script>

<Ark as="div" bind:ref {...mergedProps} />
