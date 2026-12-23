import { Center, Flex, Text } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'
import { useBrand } from '@/lib/site'

/** Site name with its first character, until a logo can be uploaded. */
export function Brand({ locale }: { locale: Locale }) {
  const { mark, title } = useBrand(locale)
  return (
    <Flex alignItems="center" flex="1" gap={['10px', '12px']} minW="0">
      <Center
        aria-hidden="true"
        bg="$primary"
        borderRadius={['7px', '8px']}
        boxSize={['28px', '32px']}
        flexShrink={0}
      >
        <Text color="#FFF" typography="body700">
          {mark}
        </Text>
      </Center>
      <Text
        color="$title"
        fontSize={['15px', '17px']}
        overflow="hidden"
        textOverflow="ellipsis"
        typography="bodyLg600"
        whiteSpace="nowrap"
      >
        {title}
      </Text>
    </Flex>
  )
}
