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
  group = false,
  help,
  id,
  label,
}: {
  children: ReactNode
  /** Several controls, such as radios, that carry the name themselves. */
  group?: boolean
  help?: string
  id: string
  label: string
}) {
  return (
    <Flex flexDirection={['column', 'row']}>
      <Flex
        alignItems="center"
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
        gap={group ? '8px' : '6px'}
        justifyContent="center"
        minH="52px"
        minW="0"
        px="16px"
        py={help ? '12px' : ['14px', '7px']}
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
