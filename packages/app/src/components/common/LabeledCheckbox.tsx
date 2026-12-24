'use client'

import { Checkbox } from '@devup-ui/components'
import { Text } from '@devup-ui/react'
import type { ComponentProps } from 'react'

/** A checkbox with its words beside it, in the size of other text on every screen. */
export function LabeledCheckbox({
  children,
  disabled,
  ...props
}: ComponentProps<typeof Checkbox>) {
  return (
    <Checkbox disabled={disabled} {...props}>
      {children ? (
        <Text color={disabled ? '$gray400' : '$text'} typography="body">
          {children}
        </Text>
      ) : undefined}
    </Checkbox>
  )
}
