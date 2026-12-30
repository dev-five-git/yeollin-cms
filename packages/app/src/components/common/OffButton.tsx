'use client'

import { Tooltip } from '@devup-ui/components'
import { Button as Plain, css, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/**
 * The button while it would not help, with the reason: in a tooltip that also comes up
 * for the keyboard, or right below on mobile, where the tooltip is only for screen
 * readers. Figma: 257:67400.
 */
export function OffButton({
  atEnd = false,
  children,
  icon,
  reason,
}: {
  /** At the end of its row, as beside a title. */
  atEnd?: boolean
  children: string
  icon: ReactNode
  reason: string
}) {
  return (
    <VStack alignItems={atEnd ? 'flex-end' : 'flex-start'} gap="4px">
      <Tooltip
        className={css({
          selectors: {
            // Not while it is hidden, or it would never be.
            '&:is(:not([hidden]), [data-closing])': {
              display: ['none', 'flex'],
            },
          },
        })}
        content={reason}
      >
        <Plain
          _before={{
            content: '""',
            display: ['block', 'none'],
            inset: '-5px -3px',
            pos: 'absolute',
          }}
          _focusVisible={{
            boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
            outline: 'none',
          }}
          alignItems="center"
          aria-disabled="true"
          bg="$gray100"
          border="solid 1px $borderLight"
          borderRadius="8px"
          color="$gray400"
          cursor="not-allowed"
          display="inline-flex"
          gap="6px"
          h={['36px', '32px']}
          pos="relative"
          px="8px"
          type="button"
          typography="caption600"
          whiteSpace="nowrap"
        >
          {icon}
          {children}
        </Plain>
      </Tooltip>
      <Text
        aria-hidden="true"
        color="$caption"
        display={['block', 'none']}
        maxW={atEnd ? '120px' : undefined}
        textAlign={atEnd ? 'right' : undefined}
        typography="caption"
        wordBreak="keep-all"
      >
        {reason}
      </Text>
    </VStack>
  )
}
