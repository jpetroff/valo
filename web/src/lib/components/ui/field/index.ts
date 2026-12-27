import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import { Field as FieldParts } from './svelte/ark/index.ts'
import FieldComponent from './svelte/field-composition.svelte'
export * from './svelte/ark/index.ts'

/**
 * Compound usage (all primitive props and snippets remain available):
 * <Field.Root required>
 *   <Field.Label>Email <Field.RequiredIndicator /></Field.Label>
 *   <Input type="email" name="email" />
 *   <Field.HelperText>Use your work email.</Field.HelperText>
 *   <Field.ErrorText>Enter a valid address.</Field.ErrorText>
 * </Field.Root>
 *
 * Editable assembled Field component. Customize its markup and props for your application.
 * Field.Root and the other subcomponents remain available for custom compositions.
 * Add application classes through `parts` (className in React, class in Svelte).
 * Tailwind users can put utility strings in those same class props after configuring
 * Tailwind in their application; this component does not require it.
 * For ordinary CSS, target the stable .spark-* selectors or install the Spark theme.
 */
export interface FieldProps {
  /** Associated label. It names the child control through the field's ids. */
  label: Snippet
  /** Extra content at the end of the label row, such as a hint or a counter. */
  labelEnd?: Snippet
  /** Optional hint connected to the control through aria-describedby. */
  helperText?: Snippet
  /** Optional error, shown when parts.root.invalid is true. */
  errorText?: Snippet
  /**
   * The control: Input, Textarea, NativeSelect, Combobox, Select, Slider, NumberInput or any
   * other input. Spark inputs read the field context for their ids and for the required,
   * invalid, disabled and read-only states, so set those once on parts.root.
   */
  children: Snippet
  /** Props for the nested primitives. Add or remove entries with the markup. */
  parts?: {
    /** required, invalid, disabled, readOnly, ids and layout classes. */
    root?: Omit<ComponentProps<typeof FieldParts.Root>, 'children'>
    /** Associated label classes and events. */
    label?: Omit<ComponentProps<typeof FieldParts.Label>, 'children'>
    /** Required marker; only shown when required. */
    requiredIndicator?: Omit<ComponentProps<typeof FieldParts.RequiredIndicator>, 'children'>
    /** Hint classes and DOM props. */
    helperText?: Omit<ComponentProps<typeof FieldParts.HelperText>, 'children'>
    /** Error classes and DOM props. */
    errorText?: Omit<ComponentProps<typeof FieldParts.ErrorText>, 'children'>
  }
}

/**
 * Assembled wrapper with attached subcomponents. Customize it freely.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/field
 * Field draws the label, required marker, helper and error text; the child draws the control.
 * @example
 * <Field parts={{ root: { required: true } }}>
 *   {#snippet label()}Email{/snippet}
 *   <Input type="email" name="email" />
 * </Field>
 */
export const Field = Object.assign(FieldComponent, FieldParts)
