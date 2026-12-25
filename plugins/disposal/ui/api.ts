import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { Locale } from '@/lib/locale'

type Words = Record<Locale, string>

/** What people choose from. */
export const MONTHS = [1, 3, 6, 12, 36, 60]

/** For how long one kind of data stays, with the words of the plugin that has it. */
export interface RetentionPeriod {
  /** Right beside a period, such as "after leaving". */
  after: Words
  /** What to call it if the data goes at once. The others can stay without an end. */
  atOnce: Words | null
  /** What to say to someone who turns the period off. */
  endless: Words | null
  /** Data with a period of its own. `counted` has {count} for the number. */
  exceptions: { count: number; counted: Words; note: Words } | null
  /** From when on it counts. */
  from: Words
  kind: string
  /** 0 is at once, and nothing until someone erases it. */
  months: number | null
  title: Words
}

/** What another period would change. */
export interface Outlook {
  /** Would go the next night. */
  overdue: number
  /** Keep the day that they have. */
  planned: number
}

/** What goes together on one day. */
export interface UpcomingDisposal {
  id: string
  items: number
  kind: string
  name: Words
  on: string
  /** Goes back to erase only what the line stands for. */
  until: number | null
  /** What to know before someone erases it. */
  warning: Words
}

export const REASONS = ['request', 'unneeded', 'other'] as const
/** Why someone erases something before its day. */
export type EraseReason = (typeof REASONS)[number]

export interface PastDisposal {
  /** Username. Nothing if the account is long gone, or if nobody did it. */
  actor: string | null
  at: string
  byItself: boolean
  detail: string | null
  items: number
  kind: string
  reason: 'expired' | 'left' | EraseReason
}

interface Page<Item> {
  items: Item[]
  total: number
}

/** Lines, each of which can stand for much. */
interface UpcomingPage extends Page<UpcomingDisposal> {
  /** How much all of the lines stand for. */
  itemCount: number
}

export const request = requestTo('/api/disposal')

const disposalKey = ['disposal']

export const periodsQuery = queryOptions({
  queryFn: () => request<{ periods: RetentionPeriod[] }>('/periods'),
  queryKey: [...disposalKey, 'periods'],
  select: ({ periods }) => periods,
  // Forms change what differs, and other administrators the rest.
  staleTime: 0,
})

export const outlookQuery = (kind: string, months: number | null) =>
  queryOptions({
    queryFn: () =>
      request<Outlook>(
        `/outlook?kind=${kind}${months === null ? '' : `&months=${months}`}`,
      ),
    queryKey: [...disposalKey, 'outlook', kind, months],
    staleTime: 10_000,
  })

const pageQuery = <Answer>(path: string, page: number, pageSize: number) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<Answer>(`/${path}?page=${page}&pageSize=${pageSize}`),
    queryKey: [...disposalKey, path, page, pageSize],
    // It goes on without anyone here.
    staleTime: 0,
  })

export const upcomingQuery = (page: number, pageSize: number) =>
  pageQuery<UpcomingPage>('upcoming', page, pageSize)

export const historyQuery = (page: number, pageSize: number) =>
  pageQuery<Page<PastDisposal>>('history', page, pageSize)
