'use client'

import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect } from 'react'

import { useMoveOn } from '@/lib/leave'
import { dismissError } from '@/lib/toast'

import { FormEditor } from './FormEditor'
import { FormList } from './FormList'

export function Forms() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

/** The list, or the form named by `edit`. The list keeps its search. */
function Screen() {
  const router = useRouter()
  const moveOn = useMoveOn()
  const pathname = usePathname()
  const params = useSearchParams()
  const edit = params.get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  const address = (name: string, value: string) => {
    const next = new URLSearchParams(params)
    if (value) next.set(name, value)
    else next.delete(name)
    const query = next.toString()
    return query ? `${pathname}?${query}` : pathname
  }

  return edit === null ? (
    <FormList
      addressOf={(id) => address('edit', id)}
      onSearch={(search) => router.replace(address('search', search))}
      search={params.get('search') ?? ''}
    />
  ) : (
    <FormEditor
      key={edit}
      id={edit === 'new' ? '' : edit}
      listAddress={address('edit', '')}
      onClose={() => moveOn(address('edit', ''))}
    />
  )
}
