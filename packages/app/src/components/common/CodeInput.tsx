'use client'

import { Center, Flex, Input, Text, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { FieldError } from './Field'

const LENGTH = 6

/** Digits of a typed or pasted code, however the app groups them. */
export const codeDigits = (raw: string) =>
  raw.replace(/\D/g, '').slice(0, LENGTH)

/**
 * Six boxes drawn over one real input, so pasting, autofill, and screen readers
 * treat the code as a single value. Figma: CM-02 (10:20962).
 */
export function CodeInput({
  describedBy,
  disabled = false,
  error,
  id,
  label,
  onChange,
  value,
}: {
  describedBy?: string
  disabled?: boolean
  error?: string
  id: string
  label: string
  onChange: (value: string) => void
  value: string
}) {
  const [focused, setFocused] = useState(false)

  return (
    <VStack gap="8px">
      <Flex gap="8px" pos="relative">
        {Array.from({ length: LENGTH }, (_, index) => {
          const active = focused && index === Math.min(value.length, LENGTH - 1)
          return (
            <Center
              key={index}
              aria-hidden="true"
              bg={disabled ? '$gray100' : '$innerBg'}
              border="solid 1px"
              borderColor={error ? '$error' : active ? '$primary' : '$border'}
              borderRadius="8px"
              boxShadow={
                error
                  ? 'inset 0 0 0 1px $error'
                  : active
                    ? 'inset 0 0 0 1px $primary'
                    : 'none'
              }
              flex="1"
              h="56px"
              transition="160ms ease-out"
              transitionProperty="border-color, box-shadow"
            >
              <Text color="$title" typography="h2">
                {value[index]}
              </Text>
            </Center>
          )
        })}
        <Input
          aria-describedby={
            [describedBy, error && `${id}-error`].filter(Boolean).join(' ') ||
            undefined
          }
          aria-invalid={error ? true : undefined}
          aria-label={label}
          autoComplete="one-time-code"
          border="none"
          cursor={disabled ? 'not-allowed' : 'text'}
          disabled={disabled}
          // Below 16px, iOS zooms the page in.
          fontSize="16px"
          h="100%"
          id={id}
          inputMode="numeric"
          inset="0"
          name={id}
          onBlur={() => setFocused(false)}
          onChange={(event) => onChange(codeDigits(event.target.value))}
          onFocus={() => setFocused(true)}
          onSelect={(event) => {
            // The boxes only show typing at the end, so keep the caret there.
            const input = event.currentTarget
            const end = input.value.length
            if (
              input.selectionStart === input.selectionEnd &&
              input.selectionEnd !== end
            )
              input.setSelectionRange(end, end)
          }}
          opacity={0}
          p="0"
          pos="absolute"
          type="text"
          value={value}
          w="100%"
        />
      </Flex>
      {error && <FieldError id={id}>{error}</FieldError>}
    </VStack>
  )
}
