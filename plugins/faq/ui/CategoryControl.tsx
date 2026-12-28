'use client'

import { Flex, Input, Text } from '@devup-ui/react'
import { useId } from 'react'

/**
 * The `SegmentedControl` for names of any length. The one of devup-ui makes all of them as
 * wide as the longest. Figma: 10:34613.
 */
export function CategoryControl<T extends string>({
  label,
  onChange,
  options,
  value,
}: {
  label: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  value: T
}) {
  const name = useId()
  return (
    <Flex
      aria-label={label}
      bg="$gray100"
      border="solid 1px $border"
      borderRadius="10px"
      p="4px"
      role="radiogroup"
      w="fit-content"
    >
      {options.map((option) => (
        <Flex
          key={option.value}
          alignItems="center"
          as="label"
          bg={option.value === value ? '$containerBackground' : 'transparent'}
          border="solid 1px"
          borderColor={option.value === value ? '$border' : 'transparent'}
          borderRadius="8px"
          boxShadow={option.value === value ? '0 1px 3px $shadow' : 'none'}
          color="$caption"
          cursor="pointer"
          h={['36px', '32px']}
          pos="relative"
          px={['11px', '13px']}
          selectors={{
            '&:has(:focus-visible)': { boxShadow: '0 0 0 2px $primary' },
            '&:hover:not(:has(:checked))': {
              bg: 'light-dark($gray200, $gray300)',
              color: '$text',
            },
          }}
          transition="background-color 160ms ease-out"
        >
          <Input
            appearance="none"
            checked={option.value === value}
            cursor="pointer"
            // The track around it counts as well, so fingers have 44px.
            h="calc(100% + 8px)"
            left="0"
            m="0"
            name={name}
            onChange={() => onChange(option.value)}
            opacity="0"
            pos="absolute"
            top="-4px"
            type="radio"
            value={option.value}
            w="100%"
          />
          <Text
            color={option.value === value ? '$title' : 'inherit'}
            fontWeight={option.value === value ? 600 : 400}
            typography="body"
            whiteSpace="nowrap"
          >
            {option.label}
          </Text>
        </Flex>
      ))}
    </Flex>
  )
}
