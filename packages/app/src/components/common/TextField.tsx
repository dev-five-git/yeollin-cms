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
      <ControlBox disabled={disabled} invalid={Boolean(error)}>
        <Input
          {...props}
          _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
          // The CSS reset fades placeholders; the design color is already the final one.
          _placeholder={{ color: '$gray400', opacity: 1 }}
          aria-describedby={describedBy(field)}
          aria-invalid={error ? true : undefined}
          bg="transparent"
          border="none"
          color="$text"
          disabled={disabled}
          flex="1"
          h="100%"
          id={id}
          minW="0"
          outline="none"
          p="0"
          typography="body"
        />
        {trailing}
      </ControlBox>
    </Field>
  )
}
