'use client'

import { PeriodPicker } from '@devup-ui/components'
import { Box, css, Flex } from '@devup-ui/react'

import { SegmentedControl } from '@/components/common/SegmentedControl'
import type { Period } from '@/lib/dashboard'
import type { Locale } from '@/lib/locale'

import type { DashboardText } from './dashboard-text'

const PRESETS = [7, 30, 90]
/** Three years, one of them a leap year. The server has the same limit. */
const MAX_DAYS = 1096

const daysBefore = (date: string, count: number) =>
  new Date(Date.parse(date) - count * 86_400_000).toISOString().slice(0, 10)

/** Which days the page is about. The dates always tell the exact period. */
export function PeriodBar({
  locale,
  onChange,
  text,
  today,
  value,
}: {
  locale: Locale
  onChange: (period: Period) => void
  text: DashboardText
  /** Today at the site, once known. */
  today?: string
  value: Period
}) {
  const range =
    'from' in value
      ? value
      : today && { from: daysBefore(today, value.days - 1), to: today }

  return (
    <Flex
      alignItems={['stretch', 'center']}
      flexDirection={['column', 'row']}
      flexWrap="wrap"
      gap={['16px', '12px']}
    >
      <SegmentedControl
        label={text.detail.period}
        onChange={(choice) => {
          if (choice !== 'custom') onChange({ days: Number(choice) })
          // Starts with the days on the screen, ready to be changed.
          else if (range) onChange(range)
        }}
        options={[
          ...PRESETS.map((days) => ({
            label: text.detail.days(days),
            value: String(days),
          })),
          { label: text.detail.custom, value: 'custom' },
        ]}
        outlined
        value={'days' in value ? String(value.days) : 'custom'}
      />
      <Box w={['100%', '300px']}>
        <PeriodPicker
          aria-label={text.detail.period}
          classNames={{ field: css({ h: ['48px', '40px'] }) }}
          colors={{
            icon: 'var(--caption)',
            primary20: 'var(--primaryBg)',
            primaryBackground: 'var(--primaryBg)',
            primaryFocus: 'var(--primary)',
          }}
          disabled={!range}
          labels={text.picker}
          locale={locale}
          max={today}
          maxDays={MAX_DAYS}
          onChange={({ end, start }) => {
            if (start && end) onChange({ from: start, to: end })
          }}
          value={
            range
              ? { end: range.to, start: range.from }
              : { end: '', start: '' }
          }
          width="100%"
        />
      </Box>
    </Flex>
  )
}
