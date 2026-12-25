'use client'

import { useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { dismissError } from '@/lib/toast'

import { MEMBERS_PATH } from './api'
import { MemberList } from './MemberList'
import { MemberScreen } from './MemberScreen'

/** The members of the site, or the one that `id` names. */
export function Members() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

/** The list and a member are two screens at one path. */
function Screen() {
  const params = useSearchParams()
  const id = params.get('id')
  /**
   * Names and emails must not end up in the address of the page. They stay here, so
   * that they are still there when someone comes back from a member.
   */
  const [search, setSearch] = useState('')
  /** The other conditions of the list, for the way back. */
  const [conditions, setConditions] = useState('')
  if (!id && params.toString() !== conditions) {
    setConditions(params.toString())
  }
  /** What to say about a member once the list is there. */
  const tell = useRef<() => void>(null)
  useEffect(() => {
    tell.current?.()
    tell.current = null
    return dismissError
  }, [id])

  if (!id) return <MemberList onSearch={setSearch} search={search} />
  return (
    <MemberScreen
      key={id}
      id={id}
      listAddress={conditions ? `${MEMBERS_PATH}?${conditions}` : MEMBERS_PATH}
      onGone={(message) => {
        tell.current = message
      }}
    />
  )
}
