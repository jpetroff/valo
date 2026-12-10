<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface TocListBaseProps extends PolymorphicProps<'ul'>, RefAttribute {}
  export interface TocListProps extends Assign<HTMLProps<'ul'>, TocListBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useTocContext } from "./use-toc-context.ts";

  let { ref = $bindable(null), ...props }: TocListProps = $props()
  const toc = useTocContext()
  const mergedProps = $derived(mergeProps(toc().getListProps(), props))
</script>

<Ark as="ul" bind:ref {...mergedProps} />
