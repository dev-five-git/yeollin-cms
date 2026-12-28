import { Flex } from '@devup-ui/react'

import { RadioButton } from './RadioButton'

export interface RadioGroupProps<T extends string> {
  /** Id of a text about the choice. */
  describedBy?: string
  disabled?: boolean
  /** Between the choices, where the design has another one than usual. Not on phones if they
   * are one below the other. */
  gap?: string
  label: string
  name: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  value: T
  /** One below the other, or only on phones. */
  vertical?: 'phone' | boolean
}

/** One of a few choices, all of them in sight. Figma: Radio (10:4033). */
export function RadioGroup<T extends string>({
  describedBy,
  disabled = false,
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
      flexDirection={[
        vertical ? 'column' : 'row',
        vertical === true ? 'column' : 'row',
      ]}
      flexWrap="wrap"
      gap={[
        // Fingers need 44px for each, one below the other.
        vertical ? '20px' : (gap ?? '24px'),
        gap ?? (vertical === true ? '12px' : '24px'),
      ]}
      role="radiogroup"
      // Fingers need more room than the 24px that show.
      selectors={{
        '& > label': { alignItems: 'center', minH: '24px' },
        '& > label::before': { inset: ['-10px -4px', '-2px 0'] },
      }}
    >
      {options.map((option) => (
        <RadioButton
          key={option.value}
          checked={option.value === value}
          disabled={disabled}
          name={name}
          onChange={() => onChange(option.value)}
          value={option.value}
        >
          {option.label}
        </RadioButton>
      ))}
    </Flex>
  )
}
