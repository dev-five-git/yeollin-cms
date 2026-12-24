import { Box, Flex, Input, Text } from '@devup-ui/react'

export interface RadioGroupProps<T extends string> {
  /** Id of a text about the choice. */
  describedBy?: string
  label: string
  name: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  value: T
}

/** Native radios in the design's shape. Figma: Radio (10:4033). */
export function RadioGroup<T extends string>({
  describedBy,
  label,
  name,
  onChange,
  options,
  value,
}: RadioGroupProps<T>) {
  return (
    <Flex
      aria-describedby={describedBy}
      aria-label={label}
      flexWrap="wrap"
      gap="24px"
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
          <Box boxSize="20px" flexShrink={0} pos="relative">
            <Input
              _checked={{ border: 'solid 6px $primary' }}
              _focusVisible={{
                boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
                outline: 'none',
              }}
              _hover={{ borderColor: '$primary' }}
              appearance="none"
              bg="#FFF"
              border="solid 1px $caption"
              borderRadius="50%"
              boxSize="20px"
              checked={option.value === value}
              cursor="pointer"
              m="0"
              name={name}
              onChange={() => onChange(option.value)}
              type="radio"
              value={option.value}
            />
          </Box>
          <Text color="$text" typography="body">
            {option.label}
          </Text>
        </Flex>
      ))}
    </Flex>
  )
}
