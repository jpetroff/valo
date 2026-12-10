<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface TocLinkBaseProps extends PolymorphicProps<'a'>, RefAttribute {}
  export interface TocLinkProps extends Assign<HTMLProps<'a'>, TocLinkBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useTocContext } from "./use-toc-context.ts";
  import { useTocItemPropsContext } from "./use-toc-item-props-context.ts";

  let { ref = $bindable(null), ...props }: TocLinkProps = $props()
  const toc = useTocContext()
  const itemProps = useTocItemPropsContext()
  const mergedProps = $derived(mergeProps(toc().getLinkProps(itemProps()), props))
</script>

<Ark as="a" bind:ref {...mergedProps} />
