import { Flex, Text, VStack } from '@devup-ui/react'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import type { ReactNode } from 'react'

export interface FieldProps {
  /** Why the value was refused and how to fix it. */
  error?: string
  help?: string
  /** The label is already on the page, for example in a table row. */
  hideLabel?: boolean
  id: string
  label: string
  /** Said below the control, about what was chosen in it. */
  note?: string
  /** Said after the label, such as (optional). */
  optional?: string
  /** What to know about a value that is accepted. An error comes first. */
  warning?: string
}

/** Ids that tie the help and error texts to the control. */
export const describedBy = ({
  error,
  help,
  hideLabel,
  id,
  note,
  warning,
}: FieldProps) =>
  [
    help && !(hideLabel && error) && `${id}-help`,
    note && `${id}-note`,
    error ? `${id}-error` : warning && `${id}-warning`,
  ]
    .filter(Boolean)
    .join(' ') || undefined

/** Label, help, and error around a form control. Figma: FormField (10:4389). */
export function Field({
  children,
  error,
  help,
  hideLabel,
  id,
  label,
  note,
  optional,
  warning,
}: FieldProps & { children: ReactNode }) {
  const helpText = help && (
    <Text
      color="$caption"
      id={`${id}-help`}
      typography="caption"
      wordBreak="keep-all"
    >
      {help}
    </Text>
  )

  return (
    <VStack
      gap={hideLabel ? '6px' : '8px'}
      pb={hideLabel && (error || help) ? '4px' : '0'}
      w="100%"
    >
      {!hideLabel && (
        <VStack>
          <Text
            as="label"
            color="$title"
            htmlFor={id}
            typography="body600"
            wordBreak="keep-all"
          >
            {label}
            {optional && (
              <Text as="span" color="$caption" ml="4px" typography="body">
                {optional}
              </Text>
            )}
          </Text>
          {helpText}
        </VStack>
      )}
      {children}
      {hideLabel && !error && helpText}
      {note && (
        <Text
          color="$caption"
          id={`${id}-note`}
          typography="caption"
          wordBreak="keep-all"
        >
          {note}
        </Text>
      )}
      {error ? (
        <FieldError id={id}>{error}</FieldError>
      ) : (
        warning && (
          <Flex
            alignItems="flex-start"
            color="$warning"
            gap="4px"
            id={`${id}-warning`}
          >
            <Flex aria-hidden="true" flexShrink={0} mt="1px">
              <WarningCircleIcon size={16} />
            </Flex>
            <Text flex="1" typography="caption" wordBreak="keep-all">
              {warning}
            </Text>
          </Flex>
        )
      )}
    </VStack>
  )
}

/** Why the control named `id` was refused. */
export function FieldError({ children, id }: { children: string; id: string }) {
  return (
    <Flex alignItems="flex-start" color="$error" gap="4px" id={`${id}-error`}>
      <Flex aria-hidden="true" flexShrink={0} mt="1px">
        <WarningCircleIcon size={16} />
      </Flex>
      <Text flex="1" typography="caption600" wordBreak="keep-all">
        {children}
      </Text>
    </Flex>
  )
}

/** Bordered box that a text or select control sits in. Figma: Input (10:3822). */
export function ControlBox({
  children,
  compact = false,
  disabled,
  invalid,
  readOnly,
}: {
  children: ReactNode
  /** 32px high, for a control that is not part of a form. */
  compact?: boolean
  disabled?: boolean
  invalid?: boolean
  /** Can be read and copied, not changed. */
  readOnly?: boolean
}) {
  return (
    <Flex
      _focusWithin={{
        borderColor: invalid ? '$error' : '$primary',
        boxShadow: invalid
          ? 'inset 0 0 0 1px $error'
          : 'inset 0 0 0 1px $primary',
      }}
      _hover={{
        borderColor: invalid
          ? '$error'
          : disabled
            ? '$borderLight'
            : '$caption',
      }}
      alignItems="center"
      bg={disabled || readOnly ? '$gray100' : '$innerBg'}
      border="solid 1px"
      borderColor={invalid ? '$error' : disabled ? '$borderLight' : '$border'}
      borderRadius="8px"
      boxShadow={invalid ? 'inset 0 0 0 1px $error' : 'none'}
      gap="8px"
      h={compact ? '32px' : ['48px', '40px']}
      pos="relative"
      px="12px"
      transition="160ms ease-out"
      transitionProperty="background-color, border-color, box-shadow"
    >
      {children}
    </Flex>
  )
}
