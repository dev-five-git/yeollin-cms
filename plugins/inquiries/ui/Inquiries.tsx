'use client'

import { useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { dismissError } from '@/lib/toast'

import { INQUIRIES_PATH } from './api'
import { InquiryList } from './InquiryList'
import { InquiryScreen } from './InquiryScreen'

/** What visitors have asked, or the inquiry that `id` names. */
export function Inquiries() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

/** The list and an inquiry are two screens at one path. */
function Screen() {
  const params = useSearchParams()
  const id = params.get('id')
  /**
   * Names and emails must not end up in the address of the page. They stay here, so
   * that they are still there when someone comes back from an inquiry.
   */
  const [search, setSearch] = useState('')
  /** The other conditions of the list, for the way back. */
  const [conditions, setConditions] = useState('')
  if (!id && params.toString() !== conditions) {
    setConditions(params.toString())
  }
  /** What to say about an inquiry once the list is there. */
  const tell = useRef<() => void>(null)
  useEffect(() => {
    tell.current?.()
    tell.current = null
    return dismissError
  }, [id])

  if (!id) return <InquiryList onSearch={setSearch} search={search} />
  return (
    <InquiryScreen
      key={id}
      id={id}
      listAddress={
        conditions ? `${INQUIRIES_PATH}?${conditions}` : INQUIRIES_PATH
      }
      onGone={(message) => {
        tell.current = message
      }}
    />
  )
}
