import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Titled section of a form or settings page. */
export function Card({
  aside,
  children,
  title,
}: {
  /** Shown at the end of the title row, for example a status badge. */
  aside?: ReactNode
  children: ReactNode
  title: string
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
      <Flex alignItems="center" gap="12px">
        <Text as="h2" color="$title" flex="1" m="0" typography="h3">
          {title}
        </Text>
        {aside}
      </Flex>
      {children}
    </VStack>
  )
}
