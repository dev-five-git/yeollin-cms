'use client'

import { Box, Flex } from '@devup-ui/react'

import { PeriodField } from '@/components/common/PeriodField'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import type { Period } from '@/lib/dashboard'
import { daysBefore } from '@/lib/days'
import type { Locale } from '@/lib/locale'

import type { DashboardText } from './dashboard-text'

const PRESETS = [7, 30, 90]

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
        <PeriodField
          label={text.detail.period}
          locale={locale}
          onChange={onChange}
          range={range || undefined}
          text={text.picker}
          today={today}
        />
      </Box>
    </Flex>
  )
}
