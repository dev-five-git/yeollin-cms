import { Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Titled section of a form or settings page. */
export function Card({
  children,
  title,
}: {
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
      <Text as="h2" color="$title" m="0" typography="h3">
        {title}
      </Text>
      {children}
    </VStack>
  )
}
