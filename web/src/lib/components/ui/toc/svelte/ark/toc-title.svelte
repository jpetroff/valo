<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface TocTitleBaseProps extends PolymorphicProps<'h2'>, RefAttribute {}
  export interface TocTitleProps extends Assign<HTMLProps<'h2'>, TocTitleBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useTocContext } from "./use-toc-context.ts";

  let { ref = $bindable(null), ...props }: TocTitleProps = $props()
  const toc = useTocContext()
  const mergedProps = $derived(mergeProps(toc().getTitleProps(), props))
</script>

<Ark as="h2" bind:ref {...mergedProps} />
