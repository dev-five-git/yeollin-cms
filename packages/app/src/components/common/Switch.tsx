'use client'

import { Toggle } from '@devup-ui/components'
import { css, Flex, Text } from '@devup-ui/react'

/** Turns something on or off. Figma: Toggle (10:4060). */
export function Switch({
  checked,
  children,
  label,
  onChange,
}: {
  checked: boolean
  /** State or name in words, shown next to the switch. */
  children: string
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
        colors={{ bg: 'var(--gray400)', hoverBg: 'var(--gray400)' }}
        onChange={onChange}
        style={{ height: 24, padding: 2, width: 40 }}
        styles={{
          toggle: {
            // The words next to it tell the state, so the knob stays plain.
            color: 'transparent',
            transform: checked ? 'translateX(16px)' : 'none',
          },
        }}
        value={checked}
      />
      <Text aria-hidden="true" color="$text" typography="body">
        {children}
      </Text>
    </Flex>
  )
}
