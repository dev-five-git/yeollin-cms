import { Dropdown } from '@devup-ui/components'
import { css } from '@devup-ui/react'

import { describedBy, Field, type FieldProps } from './Field'

export interface SelectFieldProps extends FieldProps {
  /** 32px high, for a control that is not part of a form. */
  compact?: boolean
  disabled?: boolean
  /** The list is as wide as its longest line, where the field itself is not. */
  narrow?: boolean
  onChange: (value: string) => void
  options: { label: string; value: string }[]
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
          list: css({ boxShadow: '0 4px 16px $shadow' }),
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
        onChange={onChange}
        options={options}
        value={value}
        width="100%"
      />
    </Field>
  )
}
