import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Id of the help text of a row, for the control to refer to. */
export const rowHelp = (id: string) => `${id}-help`

/**
 * Row of an `InfoTable` whose value can be changed. The name moves above the
 * control on mobile. Figma: FormTable in the settings pages.
 */
export function FormRow({
  children,
  group,
  help,
  id,
  label,
  roomy = false,
  tight = false,
  top = false,
}: {
  children: ReactNode
  /** Controls that carry the name themselves. */
  group?: 'files' | 'radios' | 'switch'
  help?: string
  id: string
  label: string
  /** As much room around the control as in a row with a help text. */
  roomy?: boolean
  /** A switch as low as the other rows of plugin settings. */
  tight?: boolean
  /** Keep the name at the top of a high row. */
  top?: boolean
}) {
  return (
    <Flex flexDirection={['column', 'row']}>
      <Flex
        alignItems={top ? 'flex-start' : 'center'}
        bg="$gray100"
        borderBottom="solid 1px $borderLight"
        flexShrink={0}
        minH="52px"
        px="16px"
        py="14px"
        w={['100%', '160px']}
      >
        {group ? (
          <Text color="$title" typography="body600" wordBreak="keep-all">
            {label}
          </Text>
        ) : (
          <Text
            as="label"
            color="$title"
            htmlFor={id}
            typography="body600"
            wordBreak="keep-all"
          >
            {label}
          </Text>
        )}
      </Flex>
      <VStack
        borderBottom="solid 1px $borderLight"
        flex="1"
        gap={group === 'radios' ? '8px' : '6px'}
        justifyContent="center"
        minH="52px"
        minW="0"
        px="16px"
        py={
          group === 'switch' && !tight
            ? '14px'
            : help
              ? '12px'
              : roomy
                ? ['12px', '14px']
                : ['14px', '7px']
        }
      >
        {help && (
          <Text
            color="$caption"
            id={rowHelp(id)}
            typography="caption"
            wordBreak="keep-all"
          >
            {help}
          </Text>
        )}
        {children}
      </VStack>
    </Flex>
  )
}
