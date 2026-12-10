<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface TocNavBaseProps extends PolymorphicProps<'nav'>, RefAttribute {
    placement?: 'left' | 'right'
  }
  export interface TocNavProps extends Assign<HTMLProps<'nav'>, TocNavBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useTocContext } from "./use-toc-context.ts";

  let { ref = $bindable(null), placement, ...props }: TocNavProps = $props()
  const toc = useTocContext()
  const mergedProps = $derived(mergeProps(toc().getNavProps(), props))
</script>

<Ark as="nav" bind:ref {...mergedProps} data-placement={placement} />
