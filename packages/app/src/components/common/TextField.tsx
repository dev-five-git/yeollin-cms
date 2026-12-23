import { Input } from '@devup-ui/react'
import type { ComponentProps, ReactNode } from 'react'

import { ControlBox, describedBy, Field, type FieldProps } from './Field'

export interface TextFieldProps
  extends
    FieldProps,
    Omit<
      ComponentProps<'input'>,
      'color' | 'height' | 'id' | 'size' | 'width'
    > {
  /** Control placed inside the right edge, such as a show-password button. */
  trailing?: ReactNode
}

export function TextField({
  disabled,
  error,
  help,
  hideLabel,
  id,
  label,
  trailing,
  ...props
}: TextFieldProps) {
  const field = { error, help, hideLabel, id, label }
  return (
    <Field {...field}>
      <TextInput
        {...props}
        aria-describedby={describedBy(field)}
        disabled={disabled}
        id={id}
        invalid={Boolean(error)}
        trailing={trailing}
      />
    </Field>
  )
}

/** Text input in its box, without the label and messages around it. */
export function TextInput({
  disabled,
  invalid = false,
  trailing,
  ...props
}: Omit<ComponentProps<'input'>, 'color' | 'height' | 'size' | 'width'> & {
  invalid?: boolean
  trailing?: ReactNode
}) {
  return (
    <ControlBox disabled={disabled} invalid={invalid}>
      <Input
        {...props}
        _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
        // The CSS reset fades placeholders; the design color is already the final one.
        _placeholder={{ color: '$gray400', opacity: 1 }}
        aria-invalid={invalid ? true : undefined}
        bg="transparent"
        border="none"
        color="$text"
        disabled={disabled}
        flex="1"
        h="100%"
        minW="0"
        outline="none"
        p="0"
        typography="body"
      />
      {trailing}
    </ControlBox>
  )
}
