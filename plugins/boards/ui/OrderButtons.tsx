'use client'

import { Flex } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { flushSync } from 'react-dom'

import { IconButton } from '@/components/common/IconButton'

/** Moves a row up or down, and keeps the focus on its buttons. */
export function OrderButtons({
  count,
  index,
  name,
  onMove,
  text,
}: {
  count: number
  index: number
  name: string
  onMove: (by: -1 | 1) => void
  text: { down: string; up: string }
}) {
  const move = (button: HTMLButtonElement, by: -1 | 1) => {
    flushSync(() => onMove(by))
    // At either end that button has nothing left to do, so the other one gets it.
    const other = button.nextElementSibling ?? button.previousElementSibling
    ;(button.disabled ? (other as HTMLElement | null) : button)?.focus()
  }
  return (
    <Flex gap="4px">
      <IconButton
        aria-label={`${name}: ${text.up}`}
        disabled={index === 0}
        onClick={(event) => move(event.currentTarget, -1)}
        outlined
      >
        <ArrowUpIcon aria-hidden="true" size={20} />
      </IconButton>
      <IconButton
        aria-label={`${name}: ${text.down}`}
        disabled={index === count - 1}
        onClick={(event) => move(event.currentTarget, 1)}
        outlined
      >
        <ArrowDownIcon aria-hidden="true" size={20} />
      </IconButton>
    </Flex>
  )
}
