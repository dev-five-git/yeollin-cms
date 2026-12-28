import { Dropdown } from '@devup-ui/components'
import { css } from '@devup-ui/react'

import { useLocale } from '@/lib/locale'

import { describedBy, Field, type FieldProps } from './Field'

/** With more than these, nobody finds one at a glance. */
const MOST_AT_A_GLANCE = 10

/** In English it has its own. */
const SEARCH = {
  en: undefined,
  ko: {
    clear: '지우기',
    empty: '맞는 항목이 없습니다',
    results: (count: number) => `${count}개`,
    search: '검색',
  },
}

export interface SelectFieldProps extends FieldProps {
  /** 32px high, for a control that is not part of a form. */
  compact?: boolean
  disabled?: boolean
  /** The list is as wide as its longest line, where the field itself is not. */
  narrow?: boolean
  onChange: (value: string) => void
  /** People also find one by its keywords. */
  options: { keywords?: string[]; label: string; value: string }[]
  value: string
}

/** One of a list that unfolds under it. Figma: Select (10:3928). */
export function SelectField({
  compact = false,
  disabled,
  error,
  help,
  hideLabel,
  id,
  label,
  narrow = compact,
  note,
  onChange,
  options,
  value,
  warning,
}: SelectFieldProps) {
  const field = { error, help, hideLabel, id, label, note, warning }
  const locale = useLocale()
  return (
    <Field {...field}>
      <Dropdown
        aria-describedby={describedBy(field)}
        aria-label={hideLabel ? label : undefined}
        className={css({
          borderColor: '$border',
          fontSize: compact ? '14px' : '15px',
          h: compact ? '32px' : ['48px', '40px'],
          // The same edge as the other fields have while they are used.
          selectors: {
            '&:hover:not(:disabled, :focus-visible, [aria-expanded=true], [aria-invalid=true])':
              { borderColor: '$caption' },
            '&:disabled': { borderColor: '$borderLight' },
            '&:focus-visible, &[aria-expanded=true]': {
              borderColor: '$primary',
              boxShadow: 'inset 0 0 0 1px $primary',
            },
            '&[aria-invalid=true]': {
              borderColor: '$error',
              boxShadow: 'inset 0 0 0 1px $error',
            },
          },
        })}
        classNames={{
          // Over the bar at the bottom of a phone, and under the header.
          list: css({ boxShadow: '0 4px 16px $shadow', zIndex: 15 }),
          option: css({ fontSize: compact ? '14px' : '15px' }),
        }}
        colors={{
          inputBackground: 'var(--innerBg)',
          inputDisabledBackground: 'var(--gray100)',
          inputDisabledText: 'var(--gray400)',
          primaryBackground: 'var(--primaryBg)',
          primaryText: 'var(--link)',
        }}
        compact={narrow}
        disabled={disabled}
        error={Boolean(error)}
        id={id}
        labels={SEARCH[locale]}
        onChange={onChange}
        options={options}
        searchable={options.length > MOST_AT_A_GLANCE}
        value={value}
        width="100%"
      />
    </Field>
  )
}
