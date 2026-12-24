import { usePathname, useRouter, useSearchParams } from 'next/navigation'

import {
  AUDIT_ACTIONS,
  type AuditAction,
  type AuditConditions,
  RECORD_KINDS,
} from '@/lib/audit-log'
import { daysBefore } from '@/lib/days'
import { PAGE_SIZES } from '@/lib/list-query'

const DATE = /^\d{4}-\d{2}-\d{2}$/
/** Days shown without any condition in the address. */
const USUAL_DAYS = 7

export interface Address extends AuditConditions {
  page: number
  pageSize: number
}

/** The conditions in the address, so they survive a reload and a return. */
export function useConditions(today: string) {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const usual = { from: daysBefore(today, USUAL_DAYS - 1), to: today }

  const kind =
    RECORD_KINDS.find((known) => known === params.get('kind')) ??
    RECORD_KINDS[0]
  const actions: readonly AuditAction[] = AUDIT_ACTIONS[kind]
  const [from, to] = [params.get('from') ?? '', params.get('to') ?? '']
  const address: Address = {
    action: actions.find((action) => action === params.get('action')) ?? '',
    actor: params.get('actor') ?? '',
    kind,
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    search: kind === 'access' ? '' : (params.get('search') ?? ''),
    ...(DATE.test(from) && DATE.test(to) && from <= to ? { from, to } : usual),
  }
  const usualPeriod = address.from === usual.from && address.to === usual.to

  /** Other conditions start at the first page again. */
  const change = (changes: Partial<Address>) => {
    const next = { ...address, page: 1, ...changes }
    const query = new URLSearchParams()
    if (next.kind !== RECORD_KINDS[0]) query.set('kind', next.kind)
    if (next.from !== usual.from || next.to !== usual.to) {
      query.set('from', next.from)
      query.set('to', next.to)
    }
    if (next.actor) query.set('actor', next.actor)
    if (next.action) query.set('action', next.action)
    if (next.search) query.set('search', next.search)
    if (next.pageSize !== PAGE_SIZES[0]) {
      query.set('pageSize', String(next.pageSize))
    }
    if (next.page > 1) query.set('page', String(next.page))
    router.replace(query.size ? `${pathname}?${query}` : pathname)
  }

  return {
    address,
    change,
    clear: () => change({ action: '', actor: '', search: '', ...usual }),
    /** Whether nobody has set a condition. */
    usual: usualPeriod && !address.actor && !address.action && !address.search,
  }
}
