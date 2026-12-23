import { Grid, Text, VStack } from '@devup-ui/react'

import type { ChartData, DayCount } from '@/lib/dashboard'
import type { Locale } from '@/lib/locale'

import { type DashboardText, withUnit } from './dashboard-text'

const NOTHING = '—'

function Fact({
  name,
  note,
  value,
  wide = false,
}: {
  name: string
  note?: string
  value: string
  /** Takes a whole row on mobile, for a value that needs the room. */
  wide?: boolean
}) {
  return (
    <VStack
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="8px"
      gridColumn={wide ? ['1 / -1', 'auto'] : undefined}
      minW="0"
      p={['16px', '24px']}
    >
      <Text as="dt" color="$text" typography="body600" wordBreak="keep-all">
        {name}
      </Text>
      <VStack as="dd" gap="8px" m="0">
        <Text color="$title" typography="h1" wordBreak="keep-all">
          {value}
        </Text>
        <Text
          color="$caption"
          minH="18px"
          typography="caption"
          wordBreak="keep-all"
        >
          {note}
        </Text>
      </VStack>
    </VStack>
  )
}

const dateText = (
  { date }: DayCount,
  locale: Locale,
  options: Intl.DateTimeFormatOptions,
) => new Date(date).toLocaleDateString(locale, { ...options, timeZone: 'UTC' })

/** Three numbers that sum a period up. */
export function PeriodSummary({
  chart,
  locale,
  previousTotal,
  text,
}: {
  /** Nothing while it loads or after it failed. */
  chart?: ChartData | null
  locale: Locale
  previousTotal: number
  text: DashboardText
}) {
  const days = chart?.days ?? []
  const count = (value: number) =>
    withUnit(value, chart?.unit[locale] ?? '', locale)
  const total = days.reduce((sum, day) => sum + day.count, 0)
  const difference = total - previousTotal
  const busiest = days.reduce<DayCount | undefined>(
    (best, day) => (day.count > (best?.count ?? 0) ? day : best),
    undefined,
  )
  const crossesYears =
    days.length > 0 &&
    days[0].date.slice(0, 4) !== days[days.length - 1].date.slice(0, 4)

  return (
    <Grid
      as="dl"
      gap="20px"
      gridTemplateColumns={[
        'repeat(2, minmax(0, 1fr))',
        'repeat(3, minmax(0, 1fr))',
      ]}
      m="0"
    >
      <Fact
        name={text.detail.totalOfPeriod}
        note={
          chart
            ? difference
              ? (difference > 0 ? text.detail.more : text.detail.fewer)(
                  count(Math.abs(difference)),
                )
              : text.detail.same
            : undefined
        }
        value={chart ? count(total) : NOTHING}
      />
      <Fact
        name={text.detail.average}
        note={
          chart
            ? text.detail.previous(count(previousTotal / days.length))
            : undefined
        }
        value={chart ? count(total / days.length) : NOTHING}
      />
      <Fact
        name={text.detail.busiest}
        note={busiest && dateText(busiest, locale, { weekday: 'long' })}
        value={
          busiest
            ? `${dateText(busiest, locale, {
                day: 'numeric',
                month: locale === 'en' ? 'short' : 'long',
                year: crossesYears ? 'numeric' : undefined,
              })} · ${count(busiest.count)}`
            : NOTHING
        }
        wide
      />
    </Grid>
  )
}
