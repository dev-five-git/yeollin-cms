'use client'

import { Box } from '@devup-ui/react'
import { type ReactNode, useEffect, useRef } from 'react'

/** Scrolls sideways where there is no room, and always shows what is chosen. */
export function SideScroll({
  children,
  count,
  value,
}: {
  /** One of its elements has `aria-selected`, or a checked radio button in it. */
  children: ReactNode
  /** How many there are to choose from. */
  count: number
  value?: string
}) {
  const row = useRef<HTMLDivElement>(null)
  // Also for people who come back, or open the address of something that is chosen.
  useEffect(() => {
    const all = row.current
    const chosen = all?.querySelector(
      '[aria-selected=true], label:has(:checked)',
    )
    if (!all || !chosen) return
    const [outer, own] = [all, chosen].map((one) => one.getBoundingClientRect())
    if (own.left >= outer.left && own.right <= outer.right) return
    // Moves only this row; scrollIntoView could also scroll the page.
    all.scrollLeft += own.left - outer.left - (outer.width - own.width) / 2
  }, [count, value])

  return (
    <Box ref={row} maxW="100%" minW="0" overflowX="auto">
      {children}
    </Box>
  )
}
