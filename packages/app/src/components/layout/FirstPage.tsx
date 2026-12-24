'use client'

import { useQuery } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useEffect } from 'react'

import { visibleTo, withoutPlugins } from '@/lib/menu'
import { hiddenMenusQuery } from '@/lib/plugins'
import { useCurrentUser } from '@/lib/session'

import { useWholeMenu } from './menu-context'

/** Goes to the first page of the menu, in a build without a page of its own here. */
export function FirstPage() {
  const router = useRouter()
  const menu = useWholeMenu()
  const user = useCurrentUser()
  const { data: hidden, isError } = useQuery(hiddenMenusQuery)

  useEffect(() => {
    if (!user || (!hidden && !isError)) return
    const { main, pinned, settings } = visibleTo(
      withoutPlugins(menu, hidden ?? []),
      user.role === 'admin',
    )
    const [first] = [...main, ...settings, ...pinned]
    router.replace(first?.links[0].path ?? '/account')
  }, [hidden, isError, menu, router, user])

  return null
}
