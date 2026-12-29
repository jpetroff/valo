<!-- A runnable, editable valo program in a page. `code` may be indented to fit
     the markup; the shared indentation is removed. -->
<script lang="ts">
  import RunnableExample from '$lib/components/Example.svelte'
  import { dedent } from './dedent'

  interface Props {
    code: string
    /** Standard input of the program. */
    stdin?: string
    /** Files the program can import or read, by path (`lib/shapes.vl`). */
    files?: Record<string, string>
    name?: string
  }

  let { code, stdin, files, name }: Props = $props()

  const clean = (files?: Record<string, string>) =>
    files && Object.fromEntries(Object.entries(files).map(([k, v]) => [k, dedent(v)]))
</script>

<RunnableExample
  code={dedent(code)}
  stdin={stdin === undefined ? undefined : dedent(stdin)}
  files={clean(files)}
  {name}
/>
