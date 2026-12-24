import { Box, Center, Flex, Text, VStack } from '@devup-ui/react'

import { Skeleton } from '@/components/common/Skeleton'
import type { Locale } from '@/lib/locale'

import type { Bar } from './bars'
import { type DashboardText, withUnit } from './dashboard-text'

/** Heights in percent for bars that are still loading. */
const WAITING = [70, 100, 58, 87, 96]

/** How many labels fit side by side. */
const LABELS = { desktop: 16, mobile: 5 }

/** Whether the label at `index` shows, so that at most `fit` of them do. */
const fits = (index: number, total: number, fit: number) =>
  index % Math.ceil(total / fit) === 0

export function BarChart({
  barHeight,
  bars,
  highest: scale,
  locale,
  small = false,
  text,
  unit,
}: {
  /** Pixels of the highest bar. */
  barHeight: number
  /** Nothing yet while it loads. */
  bars?: Bar[]
  /** Count of the highest bar among several charts of the same scale. */
  highest?: number
  locale: Locale
  /** One of several side by side, with as much room as on mobile. */
  small?: boolean
  text: DashboardText
  unit: string
}) {
  const height = `${barHeight + 56}px`

  if (!bars) {
    return (
      <Flex
        alignItems="flex-end"
        aria-hidden="true"
        justifyContent="space-between"
        mt="auto"
        pb="28px"
        px={['8px', '24px']}
        style={{ height }}
      >
        {WAITING.map((percent) => (
          <Skeleton
            key={percent}
            height={`${Math.round((barHeight * percent) / 100)}px`}
            width="48px"
          />
        ))}
      </Flex>
    )
  }

  const own = Math.max(...bars.map((bar) => bar.count))
  const highest = scale ?? own
  const narrow = small ? LABELS.mobile : LABELS.desktop
  if (!(own > 0)) {
    return (
      <Center flex="1" style={{ minHeight: height }}>
        <Text color="$caption" typography="body" wordBreak="keep-all">
          {text.chart.empty}
        </Text>
      </Center>
    )
  }

  return (
    <Flex
      alignItems="flex-end"
      as="ul"
      gap={['4px', small ? '4px' : '8px']}
      justifyContent={bars.length > 2 ? 'space-between' : 'space-around'}
      listStyle="none"
      m="0"
      // Bars stand at the bottom when the card is higher than they are.
      mt="auto"
      p="0"
      px={['8px', small ? '8px' : '24px']}
      style={{ height }}
    >
      {bars.map((bar, index) => (
        <VStack
          key={bar.period}
          alignItems="center"
          aria-label={text.chart.bar(
            bar.period,
            withUnit(bar.count, unit, locale),
          )}
          as="li"
          flex={small ? '0 1 32px' : '0 1 48px'}
          gap="8px"
          minW="0"
          title={text.chart.bar(bar.period, withUnit(bar.count, unit, locale))}
        >
          {bars.length <= 14 && (
            <Text
              aria-hidden="true"
              color="$text"
              typography="caption600"
              // Narrow bars have no room for numbers; the table shows them.
              visibility={[
                bars.length > 7 ? 'hidden' : 'visible',
                small && bars.length > 7 ? 'hidden' : 'visible',
              ]}
              whiteSpace="nowrap"
            >
              {bar.count.toLocaleString(locale)}
            </Text>
          )}
          <Box
            bg={bar.partial ? '$primaryBg' : '$primary'}
            border={bar.partial && bar.count ? 'solid 2px $primary' : 'none'}
            borderRadius={bars.length > 14 ? '3px 3px 0 0' : '6px 6px 0 0'}
            style={{
              height: bar.count
                ? Math.max(Math.round((bar.count / highest) * barHeight), 4)
                : 0,
            }}
            w="100%"
          />
          <Center aria-hidden="true" h="20px" w="0">
            <Text
              color="$caption"
              typography="caption"
              visibility={[
                fits(index, bars.length, LABELS.mobile) ? 'visible' : 'hidden',
                fits(index, bars.length, narrow) ? 'visible' : 'hidden',
              ]}
              whiteSpace="nowrap"
            >
              {bar.label}
            </Text>
          </Center>
        </VStack>
      ))}
    </Flex>
  )
}
