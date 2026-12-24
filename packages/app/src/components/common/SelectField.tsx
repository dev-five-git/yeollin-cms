import { Box, Flex } from '@devup-ui/react'
import { CaretDownIcon } from '@phosphor-icons/react/dist/ssr/CaretDown'
import type { ChangeEvent } from 'react'

import { ControlBox, describedBy, Field, type FieldProps } from './Field'

export interface SelectFieldProps extends FieldProps {
  compact?: boolean
  disabled?: boolean
  onChange: (value: string) => void
  options: { label: string; value: string }[]
  value: string
}

/** Native select in the design's box. Figma: Select (10:3928). */
export function SelectField({
  compact = false,
  disabled,
  error,
  help,
  hideLabel,
  id,
  label,
  note,
  onChange,
  options,
  value,
  warning,
}: SelectFieldProps) {
  const field = { error, help, hideLabel, id, label, note, warning }
  return (
    <Field {...field}>
      <ControlBox
        compact={compact}
        disabled={disabled}
        invalid={Boolean(error)}
      >
        <Box
          appearance="none"
          aria-describedby={describedBy(field)}
          aria-invalid={error ? true : undefined}
          aria-label={hideLabel ? label : undefined}
          as="select"
          bg="transparent"
          border="none"
          color={disabled ? '$gray400' : '$text'}
          cursor={disabled ? 'not-allowed' : 'pointer'}
          disabled={disabled}
          flex="1"
          h="100%"
          id={id}
          minW="0"
          // Reaches under the arrow, so the whole box opens the list.
          mr="-28px"
          onChange={(event: ChangeEvent<HTMLSelectElement>) =>
            onChange(event.target.value)
          }
          outline="none"
          pr="28px"
          typography={compact ? 'bodySm' : 'body'}
          value={value}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </Box>
        <Flex color="$caption" flexShrink={0} pointerEvents="none">
          <CaretDownIcon aria-hidden="true" size={20} />
        </Flex>
      </ControlBox>
    </Field>
  )
}
