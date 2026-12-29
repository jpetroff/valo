<script module lang="ts">
  import type { Snippet } from 'svelte'
  import type { UsePresenceProps } from "../../../presence/svelte/ark/use-presence.svelte.ts";
  import type { UseTooltipProps } from "./use-tooltip.svelte.ts";

  export interface TooltipRootBaseProps extends Optional<UseTooltipProps, 'id'>, UsePresenceProps {}
  export interface TooltipRootProps extends TooltipRootBaseProps {
    children?: Snippet
  }
</script>

<script lang="ts">
  import { PresenceProvider } from "../../../presence/svelte/ark/use-presence-context.ts";
import { usePresence } from "../../../presence/svelte/ark/use-presence.svelte.ts";
  import { splitPresenceProps } from "../../../presence/svelte/ark/split-presence-props.svelte.ts";
  import { TooltipProvider } from "./use-tooltip-context.ts";
  import { useTooltip } from "./use-tooltip.svelte.ts";
  import type { Optional } from "../../../_spark/svelte/ark/types.ts";

  let { open = $bindable(), triggerValue = $bindable<string | null>(), ...props }: TooltipRootProps = $props()
  const providedId = $props.id()

  const [presenceProps, localProps] = $derived(splitPresenceProps(props))
  const { children, ...useTooltipProps } = $derived(localProps)

  const resolvedProps = $derived<UseTooltipProps>({
    ...useTooltipProps,
    id: useTooltipProps.id ?? providedId,
    open,
    triggerValue,
    onOpenChange(details) {
      useTooltipProps.onOpenChange?.(details)
      if (open !== undefined) open = details.open
    },
    onTriggerValueChange(details) {
      useTooltipProps.onTriggerValueChange?.(details)
      if (triggerValue !== undefined) triggerValue = details.value
    },
  })

  const tooltip = useTooltip(() => resolvedProps)
  const machineProps = $derived<UsePresenceProps>({
    ...presenceProps,
    present: tooltip().open,
  })

  const presence = usePresence(() => machineProps)

  TooltipProvider(tooltip)
  PresenceProvider(presence)
</script>

{@render children?.()}
