'use client'

import { Toggle } from '@devup-ui/components'
import { css, Flex, Text } from '@devup-ui/react'

/** Turns something on or off. Figma: Toggle (10:4069), disabled 260:68872. */
export function Switch({
  checked,
  disabled = false,
  label,
  onChange,
  words,
}: {
  checked: boolean
  disabled?: boolean
  /** What it turns on or off, for people who do not see the row around it. */
  label: string
  onChange: (checked: boolean) => void
  /** What it says next to it in either state, unless a column tells it. Pressing that counts too. */
  words?: { off: string; on: string }
}) {
  return (
    <Flex alignItems="center">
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
          hoverBg: 'var(--caption)',
        }}
        disabled={disabled}
        onChange={onChange}
        // Between the sizes that the library has. The knob keeps 2px around it.
        // It would fade when it is disabled; the colors tell that already.
        style={{ height: 24, opacity: 1, width: 40 }}
        styles={{ toggle: { height: 20, width: 20 } }}
        value={checked}
      />
      {words && (
        <Text
          // Fingers need more room than the 24px that show.
          _before={{ content: '""', inset: '-10px 0', pos: 'absolute' }}
          aria-hidden="true"
          // Lists that open what is pressed leave a label alone.
          as="label"
          color="$text"
          cursor={disabled ? 'not-allowed' : 'pointer'}
          onClick={() => !disabled && onChange(!checked)}
          pl="8px"
          pos="relative"
          typography="body"
          userSelect="none"
          WebkitUserSelect="none"
        >
          {checked ? words.on : words.off}
        </Text>
      )}
    </Flex>
  )
}
