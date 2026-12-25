import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { todayAt } from '@/lib/days'
import type { TrashKind } from '@/lib/demo'
import type { Locale } from '@/lib/locale'

/** Something that was deleted and can come back until `expiresAt`. */
export interface TrashItem {
  deletedAt: string
  deletedBy: string
  expiresAt: string
  id: string
  /** Name of a `TrashKind`. */
  kind: string
  /** Empty for a draft without a title. */
  name: string
}

export interface TrashConditions {
  kind: string
  /** By the time of deleting. */
  order: 'asc' | 'desc'
  page: number
  pageSize: number
  search: string
}

/** An entry that stays in the trash, because its slug leads somewhere else. */
export interface TakenSlug {
  id: string
  name: string
  slug: string
  /** A slug that is free. */
  suggestion: string
}

/** An item that has nowhere to go back to. */
export interface BlockedItem {
  /** What has to come back before. Null if this one never can. */
  first: {
    id: string
    kind: string
    label: Record<Locale, string>
    name: string
  } | null
  id: string
  name: string
  note: Record<Locale, string>
  /** What is in the way, and what to call going there. */
  open: { href: string; label: Record<Locale, string> } | null
  /** What to do, in a few words. */
  title: Record<Locale, string>
}

export interface Restored {
  blocked: BlockedItem[]
  restored: string[]
  taken: TakenSlug[]
}

async function request<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(`/api/trash${path}`, {
    ...(body !== undefined && {
      body: JSON.stringify(body),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    }),
  })
  if (!response.ok) throw new Error(`trash answered ${response.status}`)
  return response.json()
}

export const trashQuery = (conditions: TrashConditions) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        order: conditions.order,
        page: String(conditions.page),
        pageSize: String(conditions.pageSize),
      })
      if (conditions.kind) query.set('kind', conditions.kind)
      if (conditions.search) query.set('search', conditions.search)
      return request<{ items: TrashItem[]; kinds: TrashKind[]; total: number }>(
        `?${query}`,
      )
    },
    queryKey: ['trash', conditions],
    // Things get here from every other screen.
    staleTime: 0,
  })

/** Leaves out what is not in the trash anymore. */
export const restoreItems = (ids: string[], slug?: string) =>
  request<Restored>('/restore', { ids, slug })

/** What else would be gone with items that are deleted for good. */
export const lossesOf = async (ids: string[]) =>
  (await request<{ notes: Record<Locale, string>[] }>('/losses', { ids })).notes

export const purgeItems = (ids: string[]) =>
  request<{ purged: number }>('/purge', { ids })

/** Content comes back as a draft. */
export const isContent = (kind: string) => kind.startsWith('content.')

/** Whole days from today until then, at the site. */
export function daysUntil(moment: string, timeZone: string) {
  const day = new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeZone,
  }).format(new Date(moment))
  return Math.max(
    0,
    (Date.parse(day) - Date.parse(todayAt(timeZone))) / 86_400_000,
  )
}
