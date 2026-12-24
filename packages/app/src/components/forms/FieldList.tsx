'use client'

import { Box, VStack } from '@devup-ui/react'
import { type RefObject, useEffect, useRef, useState } from 'react'

import type { FormField } from '@/lib/forms'

import { FieldCard } from './FieldCard'
import type { FormText } from './form-text'

/** Closer to the top or bottom of the page, dragging scrolls it. */
const EDGE = 96
const SCROLL_STEP = 8

export type Move = (from: number, to: number) => void

/** The part of the page that scrolls, below the header. */
function scrollerOf(element: HTMLElement | null) {
  let parent = element?.parentElement
  while (parent && !/auto|scroll/.test(getComputedStyle(parent).overflowY)) {
    parent = parent.parentElement
  }
  return parent ?? document.documentElement
}

/**
 * Moves the row that is dragged past the middle of the next one, and gives the
 * id of that row. The handles start it with the pointer.
 */
function useDragging(list: RefObject<HTMLElement | null>, onMove: Move) {
  const [dragged, setDragged] = useState('')
  const pointer = useRef(0)
  const grabbed = useRef(0)
  const move = useRef(onMove)
  useEffect(() => {
    move.current = onMove
  })

  useEffect(() => {
    if (!dragged) return
    let frame = 0
    const scroller = scrollerOf(list.current)
    const follow = (event: PointerEvent) => {
      pointer.current = event.clientY
    }
    const stop = () => setDragged('')
    const keepSelection = (event: Event) => event.preventDefault()
    const step = () => {
      const y = pointer.current
      const page = scroller.getBoundingClientRect()
      // Not for a row that was near the edge to start with.
      const up = y < grabbed.current && y < page.top + EDGE
      const down = y > grabbed.current && y > page.bottom - EDGE
      if (up || down) scroller.scrollBy(0, up ? -SCROLL_STEP : SCROLL_STEP)

      const rows = [...(list.current?.children ?? [])] as HTMLElement[]
      const from = rows.findIndex((row) => row.dataset.field === dragged)
      const middle = (row: HTMLElement) => {
        const { height, top } = row.getBoundingClientRect()
        return top + height / 2
      }
      if (from > 0 && y < middle(rows[from - 1])) move.current(from, from - 1)
      else if (
        from !== -1 &&
        from < rows.length - 1 &&
        y > middle(rows[from + 1])
      ) {
        move.current(from, from + 1)
      }
      frame = requestAnimationFrame(step)
    }
    frame = requestAnimationFrame(step)
    window.addEventListener('pointermove', follow)
    window.addEventListener('pointerup', stop)
    window.addEventListener('pointercancel', stop)
    document.addEventListener('selectstart', keepSelection)
    return () => {
      cancelAnimationFrame(frame)
      window.removeEventListener('pointermove', follow)
      window.removeEventListener('pointerup', stop)
      window.removeEventListener('pointercancel', stop)
      document.removeEventListener('selectstart', keepSelection)
    }
  }, [dragged, list])

  const start = (id: string, y: number) => {
    pointer.current = y
    grabbed.current = y
    setDragged(id)
  }
  return { dragged, start }
}

/** Fields of a form in their order. At most one is open. */
export function FieldList({
  consent,
  errorOf,
  fields,
  olderKind,
  onChange,
  onMove,
  onOpen,
  onRemove,
  open,
  text,
  wrong,
}: {
  /** What a new consent field asks people to agree to. */
  consent: string
  /** What is wrong with the control that has this id. */
  errorOf: (id: string) => string | undefined
  fields: FormField[]
  /** Whether the field was saved as a checkbox, which cannot be added. */
  olderKind: (id: string) => boolean
  onChange: (field: FormField) => void
  /** Has to be on the page when it returns. */
  onMove: Move
  onOpen: (id: string) => void
  onRemove: (id: string) => void
  open: string
  text: FormText
  /** Ids of the fields that have to be corrected. */
  wrong: string[]
}) {
  const list = useRef<HTMLOListElement>(null)
  const [announcement, setAnnouncement] = useState('')
  const { dragged, start } = useDragging(list, onMove)

  const step = (index: number, by: -1 | 1) => {
    const to = index + by
    if (to < 0 || to >= fields.length) return
    const { id, label } = fields[index]
    onMove(index, to)
    setAnnouncement(text.moved(label.trim() || text.unnamed, to + 1))
    // Moving the row may have taken the focus off its handle.
    document.getElementById(`${id}-handle`)?.focus()
  }

  return (
    <>
      <VStack ref={list} as="ol" gap="12px" listStyle="none" m="0" p="0">
        {fields.map((field, index) => (
          <Box key={field.id} as="li" data-field={field.id}>
            <FieldCard
              consent={consent}
              dragged={dragged === field.id}
              errorOf={errorOf}
              field={field}
              olderKind={olderKind(field.id)}
              onChange={onChange}
              onGrab={(y) => start(field.id, y)}
              onRemove={() => onRemove(field.id)}
              onStep={(by) => step(index, by)}
              onToggle={() => onOpen(open === field.id ? '' : field.id)}
              open={open === field.id}
              text={text}
              wrong={wrong.includes(field.id)}
            />
          </Box>
        ))}
      </VStack>
      <Box
        aria-live="polite"
        boxSize="1px"
        clipPath="inset(50%)"
        overflow="hidden"
        pos="absolute"
      >
        {announcement}
      </Box>
    </>
  )
}
