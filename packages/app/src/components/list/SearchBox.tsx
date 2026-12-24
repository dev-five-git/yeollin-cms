'use client'

import { Flex } from '@devup-ui/react'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { useEffect, useRef, useState } from 'react'

import { TextInput } from '@/components/common/TextField'

/** Searches while someone types, once they pause. */
export function SearchBox({
  focused = false,
  onSearch,
  placeholder,
  search,
}: {
  /** Ready to type once the page opens, unless that brings up a keyboard on screen. */
  focused?: boolean
  onSearch: (search: string) => void
  placeholder: string
  search: string
}) {
  const box = useRef<HTMLInputElement>(null)
  const [typed, setTyped] = useState(search)
  const [known, setKnown] = useState(search)
  // Conditions that were cleared elsewhere also empty the box.
  if (known !== search) {
    setKnown(search)
    if (typed.trim() !== search) setTyped(search)
  }

  useEffect(() => {
    if (focused && matchMedia('(min-width: 640px)').matches) {
      box.current?.focus()
    }
  }, [focused])

  useEffect(() => {
    if (typed.trim() === search) return
    const timer = setTimeout(() => onSearch(typed.trim()), 300)
    return () => clearTimeout(timer)
  }, [onSearch, search, typed])

  return (
    <TextInput
      ref={box}
      aria-label={placeholder}
      maxLength={200}
      onChange={(event) => setTyped(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === 'Enter' && !event.nativeEvent.isComposing)
          onSearch(typed.trim())
      }}
      placeholder={placeholder}
      trailing={
        <Flex color="$text" flexShrink={0} order={-1}>
          <MagnifyingGlassIcon aria-hidden="true" size={20} />
        </Flex>
      }
      type="search"
      value={typed}
    />
  )
}
