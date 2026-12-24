'use client'

import { TimePicker } from '@devup-ui/components'
import { css } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

/** A time of day. Figma: 260:76311. */
export function TimeField({
  label,
  locale,
  onChange,
  value,
}: {
  label: string
  locale: Locale
  onChange: (time: string) => void
  /** Such as 09:00. */
  value: string
}) {
  return (
    <TimePicker
      aria-label={label}
      classNames={{ field: css({ h: ['48px', '40px'] }) }}
      colors={{
        icon: 'var(--caption)',
        primary20: 'var(--primaryBg)',
        primaryFocus: 'var(--primary)',
      }}
      hour12={false}
      labels={{ title: label }}
      locale={locale}
      onChange={(time) => {
        if (time) onChange(time)
      }}
      value={value}
      width="100%"
    />
  )
}
