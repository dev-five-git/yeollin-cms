import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import { PAGE_SIZES } from '@/lib/list-query'

import { LOGINS, type MemberConditions, STATUSES } from './api'

const DATE = /^\d{4}-\d{2}-\d{2}$/

export interface Address extends Omit<MemberConditions, 'search'> {
  page: number
  pageSize: number
}

/** What is in the address, which leaves out what someone searches for. */
export function useConditions() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const [from, to] = [params.get('from') ?? '', params.get('to') ?? '']
  const isPeriod = DATE.test(from) && DATE.test(to) && from <= to
  const address: Address = {
    from: isPeriod ? from : '',
    kindId: params.get('kind') ?? '',
    login: LOGINS.find((one) => one === params.get('login')) ?? '',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    status: STATUSES.find((one) => one === params.get('status')) ?? '',
    to: isPeriod ? to : '',
  }

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<Address>) => {
    const next = { ...address, page: 1, ...changes }
    const query = new URLSearchParams()
    if (next.status) query.set('status', next.status)
    if (next.login) query.set('login', next.login)
    if (next.kindId) query.set('kind', next.kindId)
    if (next.from) {
      query.set('from', next.from)
      query.set('to', next.to)
    }
    if (next.pageSize !== PAGE_SIZES[0]) {
      query.set('pageSize', String(next.pageSize))
    }
    if (next.page > 1) query.set('page', String(next.page))
    if (query.toString() === params.toString()) return
    router.replace(query.size ? `${pathname}?${query}` : pathname)
  }

  return { address, change }
}
