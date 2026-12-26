import { Box } from '@devup-ui/react'
import type { ChangeEvent } from 'react'

import {
  describedBy as describedByField,
  Field,
  type FieldProps,
} from './Field'

/** Several lines of plain text. Figma: 10:3950. */
export function TextArea({
  describedBy,
  error,
  height = '88px',
  help,
  hideLabel,
  id,
  label,
  maxLength,
  note,
  onChange,
  optional,
  placeholder,
  value,
  warning,
}: FieldProps & {
  /** Ids of texts outside of the field, instead of its own. */
  describedBy?: string
  /** To start with. People can make it larger. */
  height?: string
  maxLength?: number
  onChange: (value: string) => void
  placeholder?: string
  value: string
}) {
  const field = { error, help, hideLabel, id, label, note, optional, warning }
  return (
    <Field {...field}>
      <Box
        _focus={{
          borderColor: error ? '$error' : '$primary',
          boxShadow: error
            ? 'inset 0 0 0 1px $error'
            : 'inset 0 0 0 1px $primary',
        }}
        _placeholder={{ color: '$caption' }}
        aria-describedby={describedBy ?? describedByField(field)}
        aria-invalid={error ? true : undefined}
        aria-label={hideLabel ? label : undefined}
        as="textarea"
        bg="$innerBg"
        border="solid 1px"
        borderColor={error ? '$error' : '$border'}
        borderRadius="8px"
        color="$text"
        h={height}
        id={id}
        maxLength={maxLength}
        minH="88px"
        onChange={(event: ChangeEvent<HTMLTextAreaElement>) =>
          onChange(event.target.value)
        }
        outline="none"
        placeholder={placeholder}
        px="12px"
        py="10px"
        resize="vertical"
        typography="body"
        value={value}
        w="100%"
      />
    </Field>
  )
}
