'use client'

import { Suspense, useState } from 'react'

import { InquiryList } from './InquiryList'

/** What visitors have asked. */
export function Inquiries() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  /** Names and emails must not end up in the address of the page. */
  const [search, setSearch] = useState('')
  return <InquiryList onSearch={setSearch} search={search} />
}
