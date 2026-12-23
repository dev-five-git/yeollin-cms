'use client'

import { useQuery } from '@tanstack/react-query'

import { ErrorCard } from '@/components/error/ErrorCard'
import { ErrorPage } from '@/components/error/ErrorPage'
import type { Menu } from '@/lib/menu'
import { currentUserQuery } from '@/lib/session'

import { AppShell } from './AppShell'

/** Unknown address. Without a session there is no menu to show around it. */
export function MissingPage({ menu }: { menu: Menu }) {
  const signedOut = useQuery(currentUserQuery).isError
  if (signedOut) return <ErrorCard kind="missing" />

  return (
    <AppShell menu={menu}>
      <ErrorPage kind="missing" />
    </AppShell>
  )
}
