'use client'

import { PeriodPicker } from '@devup-ui/components'
import { css } from '@devup-ui/react'
import type { ComponentProps } from 'react'

import type { Locale } from '@/lib/locale'

/** Three years, one of them a leap year. The server has the same limit. */
const MAX_DAYS = 1096

/** First and last day of a period, up to today. */
export function PeriodField({
  label,
  locale,
  onChange,
  range,
  text,
  today,
}: {
  label: string
  locale: Locale
  onChange: (range: { from: string; to: string }) => void
  range?: { from: string; to: string }
  text: ComponentProps<typeof PeriodPicker>['labels']
  /** Today at the site, once known. */
  today?: string
}) {
  return (
    <PeriodPicker
      aria-label={label}
      classNames={{ field: css({ h: ['48px', '40px'] }) }}
      colors={{
        icon: 'var(--caption)',
        primary20: 'var(--primaryBg)',
        primaryBackground: 'var(--primaryBg)',
        primaryFocus: 'var(--primary)',
      }}
      disabled={!range}
      labels={text}
      locale={locale}
      max={today}
      maxDays={MAX_DAYS}
      onChange={({ end, start }) => {
        if (start && end) onChange({ from: start, to: end })
      }}
      value={
        range ? { end: range.to, start: range.from } : { end: '', start: '' }
      }
      width="100%"
    />
  )
}
