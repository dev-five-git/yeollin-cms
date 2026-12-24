'use client'

import { Flex } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { useEffect, useRef } from 'react'

import { IconButton } from '@/components/common/IconButton'

/** Moves a row up or down, and keeps the focus on its buttons. */
export function OrderButtons({
  count,
  index,
  locked = false,
  name,
  onMove,
  text,
}: {
  count: number
  index: number
  /** Nobody can move anything now. */
  locked?: boolean
  name: string
  onMove: (by: -1 | 1) => void
  text: { down: string; up: string }
}) {
  const buttons = useRef<HTMLDivElement>(null)
  /** The button that someone pressed, until the row is in its new place. */
  const pressed = useRef<0 | 1 | null>(null)

  // Moving the row takes the focus off the button. At either end that button has
  // nothing left to do, so the other one gets it.
  useEffect(() => {
    const place = pressed.current
    if (place === null) return
    pressed.current = null
    const both = buttons.current?.querySelectorAll('button')
    const own = both?.[place]
    ;(own?.disabled ? both?.[1 - place] : own)?.focus()
  }, [index])

  const move = (place: 0 | 1) => {
    pressed.current = place
    onMove(place === 0 ? -1 : 1)
  }

  return (
    <Flex ref={buttons} gap="4px">
      <IconButton
        aria-label={`${name}: ${text.up}`}
        disabled={locked || index === 0}
        onClick={() => move(0)}
        outlined
      >
        <ArrowUpIcon aria-hidden="true" size={20} />
      </IconButton>
      <IconButton
        aria-label={`${name}: ${text.down}`}
        disabled={locked || index === count - 1}
        onClick={() => move(1)}
        outlined
      >
        <ArrowDownIcon aria-hidden="true" size={20} />
      </IconButton>
    </Flex>
  )
}
