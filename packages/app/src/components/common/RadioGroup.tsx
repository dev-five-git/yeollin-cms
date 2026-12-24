import { Flex, Text } from '@devup-ui/react'

import { RadioButton } from './RadioButton'

export interface RadioGroupProps<T extends string> {
  /** Id of a text about the choice. */
  describedBy?: string
  /** Between the choices, where the design has another one than usual. */
  gap?: string
  label: string
  name: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  value: T
  /** One below the other. */
  vertical?: boolean
}

/** Native radios in the design's shape. Figma: Radio (10:4033). */
export function RadioGroup<T extends string>({
  describedBy,
  gap,
  label,
  name,
  onChange,
  options,
  value,
  vertical = false,
}: RadioGroupProps<T>) {
  return (
    <Flex
      aria-describedby={describedBy}
      aria-label={label}
      flexDirection={vertical ? 'column' : 'row'}
      flexWrap="wrap"
      gap={gap ?? (vertical ? '12px' : '24px')}
      role="radiogroup"
    >
      {options.map((option) => (
        <Flex
          key={option.value}
          alignItems="center"
          as="label"
          cursor="pointer"
          gap="8px"
          minH="24px"
        >
          <RadioButton
            checked={option.value === value}
            name={name}
            onChange={() => onChange(option.value)}
            value={option.value}
          />
          <Text color="$text" typography="body">
            {option.label}
          </Text>
        </Flex>
      ))}
    </Flex>
  )
}
