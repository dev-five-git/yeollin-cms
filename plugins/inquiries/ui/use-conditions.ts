import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import { PAGE_SIZES } from '@/lib/list-query'

import { type InquiryState, STATES } from './api'

const DATE = /^\d{4}-\d{2}-\d{2}$/

/** Instead of a username, which only has letters and digits. */
export const ME = '@me'
export const NOBODY = '-'

export interface Address {
  /** Username, `ME`, or `NOBODY`. Empty for all of them. */
  assignee: string
  /** Both are empty for any day. */
  from: string
  /** ID of a member. Empty for everyone. */
  member: string
  page: number
  pageSize: number
  state: '' | InquiryState
  to: string
}

/** What is in the address, which leaves out what someone searches for. */
export function useConditions() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const [from, to] = [params.get('from') ?? '', params.get('to') ?? '']
  const isPeriod = DATE.test(from) && DATE.test(to) && from <= to
  const address: Address = {
    assignee: params.get('assignee') ?? '',
    from: isPeriod ? from : '',
    member: params.get('member') ?? '',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    state: STATES.find((one) => one === params.get('state')) ?? '',
    to: isPeriod ? to : '',
  }

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<Address>) => {
    const next = { ...address, page: 1, ...changes }
    const query = new URLSearchParams()
    if (next.state) query.set('state', next.state)
    if (next.assignee) query.set('assignee', next.assignee)
    if (next.member) query.set('member', next.member)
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
