import { Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** A card next to the text of an entry. */
export function SideCard({
  children,
  help,
  title,
}: {
  children: ReactNode
  help?: string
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
      <VStack gap="4px">
        <Text as="h2" color="$title" m="0" typography="h3">
          {title}
        </Text>
        {help && (
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {help}
          </Text>
        )}
      </VStack>
      {children}
    </VStack>
  )
}
