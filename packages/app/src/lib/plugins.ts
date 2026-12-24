'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'
import { useSyncExternalStore } from 'react'

/** One entry of the generated plugins.json. */
export interface Plugin {
  always_in_menu: boolean
  description?: string
  description_ko?: string
  name: string
  /** Such as `GET /api/media/file`. */
  public_apis: string[]
  /** Brings back what people delete. */
  restores_trash: boolean
  settings_page: string | null
  title?: string
  title_ko?: string
  version: string
}

/** What this browser saw last, so hidden entries do not flash on every page. */
const REMEMBERED = 'yeollin-hidden-menus'

function remember(hidden: string[]) {
  try {
    localStorage.setItem(REMEMBERED, JSON.stringify(hidden))
  } catch {
    // Storage is blocked, so the entries show until the server has answered.
  }
  return hidden
}

function remembered() {
  try {
    return localStorage.getItem(REMEMBERED) ?? '[]'
  } catch {
    return '[]'
  }
}

async function request(path: string, init?: RequestInit): Promise<string[]> {
  const response = await fetch(path, init)
  if (!response.ok) throw new Error(`${path} answered ${response.status}`)
  return remember(await response.json())
}

/** Names of the plugins that the menu leaves out. */
export const hiddenMenusQuery = queryOptions({
  queryFn: () => request('/api/menus/hidden'),
  queryKey: ['menus', 'hidden'],
})

export const showInMenu = (plugin: string, shown: boolean) =>
  request(`/api/plugins/${plugin}/menu`, {
    body: JSON.stringify({ shown }),
    headers: { 'Content-Type': 'application/json' },
    method: 'PUT',
  })

const never = () => () => {}

export function useHiddenMenus(): string[] {
  const before = useSyncExternalStore(never, remembered, () => '[]')
  return useQuery(hiddenMenusQuery).data ?? JSON.parse(before)
}
