'use client'

import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import type { ListQuery } from './content'

/** Rows on one page. The server gives at most 100. */
export const PAGE_SIZES = [20, 50, 100]

/** Conditions of the list in the address, so they are still there on return. */
export function useListQuery() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()

  const status = params.get('status')
  const query: ListQuery = {
    incomplete: params.get('incomplete') ?? '',
    order: params.get('order') === 'asc' ? 'asc' : 'desc',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    search: params.get('search') ?? '',
    sort: params.get('sort') === 'title' ? 'title' : 'updatedAt',
    status: status === 'draft' || status === 'published' ? status : '',
  }

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<ListQuery>) => {
    const next = { ...query, page: 1, ...changes }
    const search = new URLSearchParams()
    if (next.search) search.set('search', next.search)
    if (next.status) search.set('status', next.status)
    if (next.incomplete) search.set('incomplete', next.incomplete)
    if (next.sort !== 'updatedAt') search.set('sort', next.sort)
    if (next.order !== 'desc') search.set('order', next.order)
    if (next.pageSize !== PAGE_SIZES[0]) {
      search.set('pageSize', String(next.pageSize))
    }
    if (next.page > 1) search.set('page', String(next.page))
    const address = search.toString()
    router.replace(address ? `${pathname}?${address}` : pathname)
  }

  return { change, query }
}
