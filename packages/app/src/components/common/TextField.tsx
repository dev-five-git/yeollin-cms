import { Box, Flex, Input, Text, VStack } from '@devup-ui/react'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import type { ComponentProps, ReactNode } from 'react'

export interface TextFieldProps extends Omit<
  ComponentProps<'input'>,
  'color' | 'height' | 'size' | 'width'
> {
  /** Why the value was refused and how to fix it. */
  error?: string
  help?: string
  id: string
  label: string
  /** Control placed inside the right edge, such as a show-password button. */
  trailing?: ReactNode
}

/** Figma: 02_Components / FormField (10:4389) with Input (10:3822). */
export function TextField({
  disabled,
  error,
  help,
  id,
  label,
  trailing,
  ...props
}: TextFieldProps) {
  const describedBy =
    [help && `${id}-help`, error && `${id}-error`].filter(Boolean).join(' ') ||
    undefined

  return (
    <VStack gap="8px" w="100%">
      <Text
        as="label"
        color="$title"
        htmlFor={id}
        typography="body600"
        wordBreak="keep-all"
      >
        {label}
      </Text>
      <Flex
        _focusWithin={{
          borderColor: error ? '$error' : '$primary',
          boxShadow: error
            ? 'inset 0 0 0 1px $error'
            : 'inset 0 0 0 1px $primary',
        }}
        _hover={{
          borderColor: error
            ? '$error'
            : disabled
              ? '$borderLight'
              : '$caption',
        }}
        alignItems="center"
        bg={disabled ? '$gray100' : '$innerBg'}
        border="solid 1px"
        borderColor={error ? '$error' : disabled ? '$borderLight' : '$border'}
        borderRadius="8px"
        boxShadow={error ? 'inset 0 0 0 1px $error' : 'none'}
        gap="8px"
        h={['48px', '40px']}
        px="12px"
        transition="160ms ease-out"
        transitionProperty="background-color, border-color, box-shadow"
      >
        <Input
          {...props}
          _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
          // The CSS reset fades placeholders; the design color is already the final one.
          _placeholder={{ color: '$gray400', opacity: 1 }}
          aria-describedby={describedBy}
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
      </Flex>
      {help && (
        <Text
          color="$caption"
          id={`${id}-help`}
          typography="caption"
          wordBreak="keep-all"
        >
          {help}
        </Text>
      )}
      {error && (
        <Flex alignItems="center" color="$error" gap="4px" id={`${id}-error`}>
          <Box aria-hidden="true" boxSize="16px" flexShrink={0}>
            <WarningCircleIcon size={16} />
          </Box>
          <Text flex="1" typography="caption600" wordBreak="keep-all">
            {error}
          </Text>
        </Flex>
      )}
    </VStack>
  )
}
