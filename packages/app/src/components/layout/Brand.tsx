import { Flex, Text } from '@devup-ui/react'

import { BrandMark } from '@/components/common/BrandMark'
import type { Locale } from '@/lib/locale'
import { useBrand } from '@/lib/site'

/** Logo and name of the admin. */
export function Brand({ locale }: { locale: Locale }) {
  const brand = useBrand(locale)
  return (
    <Flex alignItems="center" flex="1" gap={['10px', '12px']} minW="0">
      <BrandMark brand={brand} />
      <Text
        color="$title"
        fontSize={['15px', '17px']}
        overflow="hidden"
        textOverflow="ellipsis"
        typography="bodyLg600"
        whiteSpace="nowrap"
      >
        {brand.title}
      </Text>
    </Flex>
  )
}
