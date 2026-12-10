import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import type { PropTypes } from '../../../_spark/svelte/zag/index.ts'
import type * as toast from '../../common/zag/toast/index.ts'
import type { Snippet } from 'svelte'
import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";

export interface UseToastContext extends Accessor<toast.Api<PropTypes, Snippet>> {}

export const [ToastProvider, useToastContext] = createContext<UseToastContext>({
  name: 'ToastContext',
  hookName: 'useToastContext',
  providerName: '<ToastProvider />',
})
