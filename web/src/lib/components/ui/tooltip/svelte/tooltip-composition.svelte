<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { TooltipProps } from '../index.ts'
  import { Tooltip as ComponentParts } from './ark/index.ts'
  import { cn } from '../../_spark/utils/spark-utils.ts'

  let { content, trigger, showArrow = true, parts = {} }: TooltipProps = $props()
</script>

<ComponentParts.Root {...parts.root}>
  <!-- A snippet renders its own element as the trigger; a string is plain text in a native button. -->
  {#if typeof trigger === 'string'}
    <ComponentParts.Trigger {...parts.trigger} class={cn('spark-text-trigger', parts.trigger?.class)}>
      {trigger}
    </ComponentParts.Trigger>
  {:else}
    <ComponentParts.Trigger {...parts.trigger} asChild={trigger} />
  {/if}
  <ComponentParts.Positioner {...parts.positioner}>
    <ComponentParts.Content {...parts.content}>
      {#if showArrow}<ComponentParts.Arrow {...parts.arrow}><ComponentParts.ArrowTip /></ComponentParts.Arrow>{/if}
      {@render content()}
    </ComponentParts.Content>
  </ComponentParts.Positioner>
</ComponentParts.Root>
