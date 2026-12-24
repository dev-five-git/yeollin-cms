'use client'

import { Toggle } from '@devup-ui/components'
import { css, Flex, Text } from '@devup-ui/react'

/** Turns something on or off. Figma: Toggle (10:4060), disabled 260:68872. */
export function Switch({
  checked,
  children,
  disabled = false,
  label,
  onChange,
}: {
  checked: boolean
  /** State or name in words next to the switch, unless a heading tells it. */
  children?: string
  disabled?: boolean
  /** What it turns on or off, for people who do not see the row around it. */
  label: string
  onChange: (checked: boolean) => void
}) {
  return (
    <Flex alignItems="center" gap="8px">
      <Toggle
        aria-label={label}
        className={css({
          // Fingers need more room than the 24px that show.
          _before: { content: '""', inset: '-10px -4px', pos: 'absolute' },
        })}
        classNames={{
          toggle: disabled
            ? css({ _themeDark: { bg: '$caption' } })
            : undefined,
        }}
        colors={{
          bg: 'var(--gray400)',
          disabledBg: 'var(--border)',
          hoverBg: 'var(--gray400)',
        }}
        disabled={disabled}
        onChange={onChange}
        // Between the sizes that the library has. The knob keeps 2px around it.
        // It would fade when it is disabled; the colors tell that already.
        style={{ height: 24, opacity: 1, width: 40 }}
        styles={{ toggle: { height: 20, width: 20 } }}
        value={checked}
      />
      {children && (
        <Text aria-hidden="true" color="$text" typography="body">
          {children}
        </Text>
      )}
    </Flex>
  )
}
