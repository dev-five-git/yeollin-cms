'use client'

import { Flex } from '@devup-ui/react'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { useEffect, useState } from 'react'

import { TextInput } from '@/components/common/TextField'

/** Searches while someone types, once they pause. */
export function SearchBox({
  onSearch,
  placeholder,
  search,
}: {
  onSearch: (search: string) => void
  placeholder: string
  search: string
}) {
  const [typed, setTyped] = useState(search)
  const [known, setKnown] = useState(search)
  // Conditions that were cleared elsewhere also empty the box.
  if (known !== search) {
    setKnown(search)
    if (typed.trim() !== search) setTyped(search)
  }

  useEffect(() => {
    if (typed.trim() === search) return
    const timer = setTimeout(() => onSearch(typed.trim()), 300)
    return () => clearTimeout(timer)
  }, [onSearch, search, typed])

  return (
    <TextInput
      aria-label={placeholder}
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
