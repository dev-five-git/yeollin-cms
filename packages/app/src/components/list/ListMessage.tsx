import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Takes the place of the rows. Figma: ST-02 to ST-04. */
export function ListMessage({
  children,
  failed = false,
  icon,
  title,
}: {
  /** What the person can do about it. */
  children?: ReactNode
  failed?: boolean
  icon: ReactNode
  title: string
}) {
  return (
    <VStack
      alignItems="center"
      aria-live="polite"
      gap="16px"
      px="24px"
      py="48px"
    >
      <Flex
        aria-hidden="true"
        bg={failed ? '$errorBg' : '$gray100'}
        borderRadius="24px"
        color={failed ? '$error' : '$caption'}
        p="12px"
      >
        {icon}
      </Flex>
      <Text
        color="$title"
        textAlign="center"
        typography="bodyLg600"
        wordBreak="keep-all"
      >
        {title}
      </Text>
      {children}
    </VStack>
  )
}
