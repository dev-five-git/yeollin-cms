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
  note,
  optional,
  trailing,
  warning,
  ...props
}: TextFieldProps) {
  const field = { error, help, hideLabel, id, label, note, optional, warning }
  return (
    <Field {...field}>
      <TextInput
        {...props}
        aria-describedby={describedBy(field)}
        aria-label={hideLabel ? label : undefined}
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
    <ControlBox disabled={disabled} invalid={invalid} readOnly={props.readOnly}>
      <Input
        {...props}
        _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
        aria-invalid={invalid ? true : undefined}
        bg="transparent"
        border="none"
        color={props.readOnly ? '$caption' : '$text'}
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
