import { Flex, Text, VStack } from '@devup-ui/react'

import { useLocale } from '@/lib/locale'

import type { RetentionPeriod } from './api'
import { type DisposalText, periodName } from './disposal-text'

/** For how long everything stays, at a glance. Figma: 10:37437 and 124:183622. */
export function PeriodsCard({
  periods,
  text,
}: {
  periods: RetentionPeriod[]
  text: DisposalText
}) {
  const locale = useLocale()
  return (
    <Flex
      as="dl"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      columnGap="32px"
      flexDirection={['column', 'row']}
      flexWrap="wrap"
      m="0"
      px="20px"
      py="16px"
      rowGap={['32px', '16px']}
    >
      {periods.map((period) => {
        const name = periodName(period, period.months, locale)
        const { count, counted } = period.exceptions ?? { count: 0 }
        return (
          <VStack key={period.kind} gap="2px">
            <Text as="dt" color="$caption" typography="caption">
              {period.title[locale]}
            </Text>
            <Text
              as="dd"
              color="$title"
              m="0"
              typography="body600"
              wordBreak="keep-all"
            >
              {[
                period.months ? text.within(name, period.after[locale]) : name,
                count > 0 &&
                  counted?.[locale].replace('{count}', count.toLocaleString()),
              ]
                .filter(Boolean)
                .join(' · ')}
            </Text>
          </VStack>
        )
      })}
    </Flex>
  )
}
