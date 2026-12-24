import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Takes the place of the results. Figma: 36:28370, 36:28636. */
export function SearchMessage({
  children,
  icon,
  note,
  title,
}: {
  /** What the person can do about it. */
  children?: ReactNode
  icon: ReactNode
  note?: string
  title: string
}) {
  return (
    <VStack
      alignItems="center"
      aria-live="polite"
      bg="$containerBackground"
      border="solid 1px $border"
      borderRadius="12px"
      gap="8px"
      px="24px"
      py="64px"
      textAlign="center"
      wordBreak="keep-all"
    >
      <Flex
        aria-hidden="true"
        bg="$gray100"
        borderRadius="24px"
        color="$caption"
        mb="8px"
        p="12px"
      >
        {icon}
      </Flex>
      <Text color="$title" overflowWrap="anywhere" typography="bodyLg600">
        {title}
      </Text>
      {note && (
        <Text color="$caption" typography="body">
          {note}
        </Text>
      )}
      {children && <Flex mt="16px">{children}</Flex>}
    </VStack>
  )
}
