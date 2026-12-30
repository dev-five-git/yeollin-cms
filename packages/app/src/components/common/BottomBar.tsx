'use client'

import { Box, Flex } from '@devup-ui/react'
import { type ReactNode, useRef } from 'react'

import { useAboveBar } from '@/lib/above-bar'

/** Buttons that stay at the bottom of the screen on mobile. */
export function BottomBar({
  children,
  note,
}: {
  children: ReactNode
  /** What people should know before they press one of them. */
  note?: ReactNode
}) {
  const bar = useRef<HTMLDivElement>(null)
  useAboveBar(bar, 16)
  return (
    <>
      {/* Lets the last card scroll out from behind the bar, and a toast above it. */}
      <Box
        display={['block', 'none']}
        h={
          note
            ? 'calc(var(--above-bar, 68px) + var(--toast-room, 0px))'
            : 'calc(68px + var(--toast-room, 0px))'
        }
      />
      <Flex
        ref={bar}
        bg="$containerBackground"
        borderTop="solid 1px $borderLight"
        bottom="0"
        boxShadow="0 -4px 16px $shadow"
        display={['flex', 'none']}
        flexWrap="wrap"
        gap="8px"
        left="0"
        pb="calc(12px + env(safe-area-inset-bottom))"
        pos="fixed"
        pt="12px"
        px="16px"
        right="0"
        selectors={{ '& > button': { flex: '1' } }}
        styleVars={{ buttonHeight: '44px' }}
        zIndex={10}
      >
        {note && <Box w="100%">{note}</Box>}
        {children}
      </Flex>
    </>
  )
}
