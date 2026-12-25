'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'
import { useSyncExternalStore } from 'react'

import type { Locale } from './locale'

export interface Collection {
  /** Whether nobody else finds it in the search. */
  adminOnly?: boolean
  label: string
  labelKo?: string
  name: string
  /** Address of its list. */
  pagePath: string
  /** Whether the search finds it. True if left out. */
  searched?: boolean
}

/** What every screen knows about the plugins of the build. */
export interface Plugin {
  /** Administrators choose with it for how long personal data stays. */
  chooses_periods?: boolean
  /** Also those that the plugin has its own screens for. */
  collections?: Collection[]
  name: string
  /** Brings back what people delete. */
  restores_trash?: boolean
  title?: string
  title_ko?: string
}

/** One entry of the generated plugins.json. */
export interface ListedPlugin extends Plugin {
  always_in_menu: boolean
  description?: string
  description_ko?: string
  own_content?: Collection[]
  /** Such as `GET /api/media/file`. */
  public_apis: string[]
  settings_page: string | null
  version: string
}

export const titleOf = (
  { name, title, title_ko }: Plugin,
  locale: Locale,
): string => (locale === 'ko' && title_ko) || title || name

/** What people call the entries of a collection, or its name. */
export function collectionTitle(
  plugins: Plugin[],
  name: string,
  locale: Locale,
): string {
  const collection = plugins
    .flatMap(({ collections = [] }) => collections)
    .find((known) => known.name === name)
  if (!collection) return name
  return (locale === 'ko' && collection.labelKo) || collection.label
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
