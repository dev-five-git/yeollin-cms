import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** Rows of a name and a value. Names move above the values on mobile. Figma: 36:27471. */
export function InfoTable({ children }: { children: ReactNode }) {
  return <VStack borderTop="solid 1px $border">{children}</VStack>
}

export function InfoRow({
  children,
  control,
  label,
}: {
  children: ReactNode
  /** Id of the form control in this row, which the name then labels. */
  control?: string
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
        {control ? (
          <Text
            as="label"
            color="$text"
            htmlFor={control}
            typography="body600"
            wordBreak="keep-all"
          >
            {label}
          </Text>
        ) : (
          <Text color="$text" typography="body600" wordBreak="keep-all">
            {label}
          </Text>
        )}
      </Flex>
      <Flex
        alignItems="center"
        borderBottom="solid 1px $borderLight"
        flex="1"
        minH="52px"
        minW="0"
        px={control ? '8px' : '16px'}
        py={control ? '6px' : '14px'}
      >
        {children}
      </Flex>
    </Flex>
  )
}
