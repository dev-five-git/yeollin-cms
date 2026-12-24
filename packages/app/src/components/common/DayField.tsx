'use client'

import { DatePicker } from '@devup-ui/components'
import { css } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import { periodText } from './period-text'

/** One day. Figma: 02_Components / Date. */
export function DayField({
  label,
  locale,
  min,
  onChange,
  value,
  width = '100%',
}: {
  label: string
  locale: Locale
  min?: string
  onChange: (day: string) => void
  /** Such as 2026-11-09. */
  value: string
  width?: string
}) {
  const { back: _, calendar: _calendar, ...labels } = periodText(locale)
  return (
    <DatePicker
      aria-label={label}
      classNames={{ field: css({ h: ['48px', '40px'] }) }}
      colors={{
        icon: 'var(--caption)',
        primary20: 'var(--primaryBg)',
        primaryBackground: 'var(--primaryBg)',
        primaryFocus: 'var(--primary)',
      }}
      labels={{ ...labels, calendar: label, outOfRange: undefined }}
      locale={locale}
      min={min}
      onChange={(day) => {
        if (day) onChange(day)
      }}
      value={value}
      width={width}
    />
  )
}
