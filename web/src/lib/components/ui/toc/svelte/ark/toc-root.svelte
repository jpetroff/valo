<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";
  import type { UseTocProps } from "./use-toc.svelte.ts";

  export interface TocRootBaseProps extends UseTocProps, PolymorphicProps<'div'>, RefAttribute {}
  export interface TocRootProps extends Assign<HTMLProps<'div'>, TocRootBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { createSplitProps } from "../../../_spark/svelte/ark/utils/create-split-props.ts";
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { TocProvider } from "./use-toc-context.ts";
  import { useToc } from "./use-toc.svelte.ts";

  let { ref = $bindable(null), activeIds = $bindable<string[]>(), ...props }: TocRootProps = $props()
  const providedId = $props.id()

  const [useTocProps, localProps] = $derived(
    createSplitProps<UseTocProps>()(props, [
      'activeIds',
      'autoScroll',
      'defaultActiveIds',
      'scrollEl',
      'id',
      'ids',
      'items',
      'multiple',
      'onActiveChange',
      'rootMargin',
      'scrollBehavior',
      'threshold',
    ]),
  )

  const resolvedProps = $derived<UseTocProps>({
    ...useTocProps,
    id: useTocProps.id ?? providedId,
    activeIds,
    onActiveChange(details) {
      useTocProps.onActiveChange?.(details)
      if (activeIds !== undefined) activeIds = details.activeIds
    },
  })
  const toc = useToc(() => resolvedProps)
  const mergedProps = $derived(mergeProps(toc().getRootProps(), localProps))

  TocProvider(toc)
</script>

<Ark as="div" bind:ref {...mergedProps} />
