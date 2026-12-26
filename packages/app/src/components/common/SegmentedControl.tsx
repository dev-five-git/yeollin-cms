'use client'

import { Flex, Input, Text } from '@devup-ui/react'
import { useId } from 'react'

/** A few choices side by side, one of them picked. Figma: 10:34613. */
export function SegmentedControl<T extends string>({
  label,
  onChange,
  options,
  outlined = false,
  value,
}: {
  label: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  /** On the page itself, where the gray track needs an edge. */
  outlined?: boolean
  value: T
}) {
  const name = useId()
  return (
    <Flex
      aria-label={label}
      bg="$gray100"
      border={outlined ? 'solid 1px $border' : 'none'}
      borderRadius="10px"
      p="4px"
      role="radiogroup"
      w="fit-content"
    >
      {options.map((option) => (
        <Flex
          key={option.value}
          _focusWithin={{ boxShadow: '0 0 0 2px $primary' }}
          alignItems="center"
          as="label"
          bg={option.value === value ? '$containerBackground' : 'transparent'}
          borderRadius="8px"
          boxShadow={option.value === value ? '0 1px 3px $shadow' : 'none'}
          cursor="pointer"
          h={['36px', '32px']}
          pos="relative"
          px={['12px', '14px']}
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
            color={option.value === value ? '$title' : '$caption'}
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
