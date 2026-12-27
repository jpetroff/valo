<!-- Editable notification-region composition; store title/description values are snippets. -->
<script lang="ts">
  import type { ToastProps } from '../index.ts'
  import { Toast as ComponentParts, Toaster } from './ark/index.ts'
  import { Button } from '../../button/index.ts'
  let { toaster, parts = {} }: ToastProps = $props()
</script>

<Toaster {...parts.toaster} {toaster}>
  {#snippet children(toast)}
    <ComponentParts.Root data-layout="toast" data-combo="block" {...parts.root}>
      <div data-combo={toast().description ? 'mid multiline' : 'mid'}>
        {#if toast().title}
          <ComponentParts.Title {...parts.title}>{@render toast().title?.()}</ComponentParts.Title>
        {/if}
        {#if toast().description}
          <ComponentParts.Description {...parts.description}>{@render toast().description?.()}</ComponentParts.Description>
        {/if}
      </div>
      <div data-combo="trailing center">
        <ComponentParts.CloseTrigger {...parts.closeTrigger}>
          {#snippet asChild(props)}<Button variant="outline" {...props()}>Dismiss</Button>{/snippet}
        </ComponentParts.CloseTrigger>
      </div>
    </ComponentParts.Root>
  {/snippet}
</Toaster>
