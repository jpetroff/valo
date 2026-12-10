import { useEnvironmentContext } from "../../../_spark/svelte/ark/providers/environment/use-environment-context.ts";
import { useLocaleContext } from "../../../_spark/svelte/ark/providers/locale/use-locale-context.ts";
import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import type { Optional } from "../../../_spark/svelte/ark/types.ts";
import * as toc from '../../common/zag/toc/index.ts'
import { type PropTypes, normalizeProps, useMachine } from '../../../_spark/svelte/zag/index.ts'
import { type MaybeFunction, runIfFn } from '../../../_spark/common/zag/utils/index.ts'

export interface UseTocProps extends Optional<Omit<toc.Props, 'dir' | 'getRootNode'>, 'id'> {}
export interface UseTocApi extends toc.Api<PropTypes> {}
export interface UseTocReturn extends Accessor<UseTocApi> {}

export const useToc = (props?: MaybeFunction<UseTocProps>): UseTocReturn => {
  const env = useEnvironmentContext()
  const locale = useLocaleContext()

  const machineProps = $derived.by(() => {
    const resolvedProps = runIfFn(props)
    return {
      dir: locale().dir,
      getRootNode: env().getRootNode,
      ...resolvedProps,
    }
  })

  const service = useMachine(toc.machine, () => machineProps)
  const api = $derived(toc.connect(service, normalizeProps))
  return () => api
}
