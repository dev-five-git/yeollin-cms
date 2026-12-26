'use client'

import { Checkbox } from '@devup-ui/components'
import { Text } from '@devup-ui/react'
import type { ComponentProps } from 'react'

/** A checkbox with its words beside it, in the size of other text on every screen. Figma: 10:4000. */
export function LabeledCheckbox({
  children,
  disabled,
  ...props
}: ComponentProps<typeof Checkbox>) {
  return (
    <Checkbox disabled={disabled} {...props}>
      {children ? (
        <Text
          // Fingers need more room than the line of text and the box before it.
          _before={{
            content: '""',
            display: ['block', 'none'],
            inset: '-12px 0 -12px -32px',
            pos: 'absolute',
          }}
          color={disabled ? '$gray400' : '$text'}
          pos="relative"
          typography="body"
        >
          {children}
        </Text>
      ) : undefined}
    </Checkbox>
  )
}
