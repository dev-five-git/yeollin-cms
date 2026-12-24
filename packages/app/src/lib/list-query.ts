'use client'

import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import type { ListQuery } from './content'

/** Rows on one page. The server gives at most 100. */
export const PAGE_SIZES = [20, 50, 100]

const SORTS = ['publishedAt', 'title', 'updatedAt'] as const

/** Conditions of the list in the address, so they are still there on return. */
export function useListQuery<Filter extends string = never>({
  filters = [],
  keep = [],
  sort: usual = 'updatedAt',
  statuses = ['draft', 'published'],
}: {
  /** What only this list can be narrowed down by. */
  filters?: Filter[]
  /** Other parts of the address, which say what is listed. */
  keep?: string[]
  /** What it is sorted by at first. */
  sort?: ListQuery['sort']
  statuses?: string[]
} = {}) {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()

  type Query = ListQuery & Record<Filter, string>
  const status = params.get('status') ?? ''
  const query = {
    incomplete: params.get('incomplete') ?? '',
    order: params.get('order') === 'asc' ? 'asc' : 'desc',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    search: params.get('search') ?? '',
    sort: SORTS.find((sort) => sort === params.get('sort')) ?? usual,
    status: statuses.includes(status) ? status : '',
    ...Object.fromEntries(
      filters.map((name) => [name, params.get(name) ?? '']),
    ),
  } as Query

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<Query>) => {
    const next: Query = { ...query, page: 1, ...changes }
    const list: ListQuery = next
    const search = new URLSearchParams()
    for (const name of keep) {
      const value = params.get(name)
      if (value) search.set(name, value)
    }
    if (list.search) search.set('search', list.search)
    for (const name of filters) if (next[name]) search.set(name, next[name])
    if (list.status) search.set('status', list.status)
    if (list.incomplete) search.set('incomplete', list.incomplete)
    if (list.sort !== usual) search.set('sort', list.sort)
    if (list.order !== 'desc') search.set('order', list.order)
    if (list.pageSize !== PAGE_SIZES[0]) {
      search.set('pageSize', String(list.pageSize))
    }
    if (list.page > 1) search.set('page', String(list.page))
    const address = search.toString()
    router.replace(address ? `${pathname}?${address}` : pathname)
  }

  return { change, query }
}
