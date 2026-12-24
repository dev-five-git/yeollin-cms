import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import type { SearchConditions } from './api'

/** The conditions in the address, so they are still there after editing a result. */
export function useConditions() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const status = params.get('status')
  const conditions: SearchConditions = {
    language: params.get('language') ?? '',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    q: params.get('q') ?? '',
    status: status === 'draft' || status === 'published' ? status : '',
  }

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<SearchConditions>) => {
    const next = { ...conditions, page: 1, ...changes }
    const query = new URLSearchParams()
    if (next.q) query.set('q', next.q)
    if (next.status) query.set('status', next.status)
    if (next.language) query.set('language', next.language)
    if (next.page > 1) query.set('page', String(next.page))
    router.replace(query.size ? `${pathname}?${query}` : pathname)
  }

  return { change, conditions }
}
