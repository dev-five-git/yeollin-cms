import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Section of a form or settings page. */
export function Card({
  aside,
  children,
  description,
  title,
}: {
  /** Shown at the end of the title row, for example a status badge. */
  aside?: ReactNode
  children: ReactNode
  description?: string
  /** Left out if the title of the page says it already. */
  title?: string
}) {
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      p={['16px', '24px']}
    >
      {title && (
        <Flex alignItems="center" gap="12px">
          <VStack flex="1" gap="4px" minW="0">
            <Text as="h2" color="$title" m="0" typography="h3">
              {title}
            </Text>
            {description && (
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {description}
              </Text>
            )}
          </VStack>
          {aside}
        </Flex>
      )}
      {children}
    </VStack>
  )
}
