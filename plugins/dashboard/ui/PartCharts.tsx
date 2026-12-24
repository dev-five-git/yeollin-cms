import { Flex, Grid, Text, VStack } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import { BarChart } from './BarChart'
import type { PartBars } from './bars'
import { type DashboardText, withUnit } from './dashboard-text'

/** A small chart for each part, all of the same scale. Figma: 263:82021, 263:82394. */
export function PartCharts({
  locale,
  parts,
  text,
  unit,
}: {
  locale: Locale
  parts: PartBars[]
  text: DashboardText
  unit: string
}) {
  const highest = Math.max(
    ...parts.flatMap(({ bars }) => bars.map((bar) => bar.count)),
  )
  return (
    <Grid
      as="ul"
      gap={['12px', '16px']}
      gridTemplateColumns="repeat(auto-fill, minmax(min(260px, 100%), 1fr))"
      listStyle="none"
      m="0"
      p="0"
    >
      {parts.map(({ bars, id, name, total }) => (
        <VStack
          key={id}
          aria-label={name}
          as="li"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="12px"
          minW="0"
          p="16px"
        >
          <Flex gap="8px">
            <Text
              color="$title"
              flex="1"
              overflow="hidden"
              textOverflow="ellipsis"
              title={name}
              typography="body600"
              whiteSpace="nowrap"
            >
              {name}
            </Text>
            <Text color="$title" typography="body600" whiteSpace="nowrap">
              {withUnit(total, unit, locale)}
            </Text>
          </Flex>
          <BarChart
            barHeight={80}
            bars={bars}
            highest={highest}
            locale={locale}
            small
            text={text}
            unit={unit}
          />
        </VStack>
      ))}
    </Grid>
  )
}
