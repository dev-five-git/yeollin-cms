'use client'

import { TimePicker } from '@devup-ui/components'
import { css } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import { periodText } from './period-text'

const TEXT = {
  en: { hour: 'Hour', minute: 'Minute', missing: 'There is no such time.' },
  ko: {
    hour: '시',
    hourUnit: '시',
    minute: '분',
    minuteUnit: '분',
    missing: '없는 시각입니다.',
  },
}

/** A time of day. Figma: 260:76311. */
export function TimeField({
  disabled,
  invalid,
  label,
  locale,
  onChange,
  value,
}: {
  disabled?: boolean
  invalid?: boolean
  label: string
  locale: Locale
  onChange: (time: string) => void
  /** Such as 09:00. */
  value: string
}) {
  const { cancel, close, confirm } = periodText(locale)
  return (
    <TimePicker
      aria-label={label}
      classNames={{ field: css({ h: ['48px', '40px'] }) }}
      colors={{
        icon: 'var(--caption)',
        primary20: 'var(--primaryBg)',
        primaryFocus: 'var(--primary)',
      }}
      disabled={disabled}
      error={invalid}
      hour12={false}
      labels={{ ...TEXT[locale], cancel, close, confirm, title: label }}
      locale={locale}
      onChange={(time) => {
        if (time) onChange(time)
      }}
      value={value}
      width="100%"
    />
  )
}
