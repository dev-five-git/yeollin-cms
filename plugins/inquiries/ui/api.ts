import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { ExportReason } from '@/lib/export-reason'

export const INQUIRIES_PATH = '/inquiries'

export const STATES = ['received', 'working', 'done'] as const
export type InquiryState = (typeof STATES)[number]

/** Names of administrators, by their usernames. Those without a name are left out. */
export type People = Record<string, string>

export interface InquiryRow {
  /** Username. Empty if the account is long gone. */
  assignee: string | null
  createdAt: string
  id: string
  /** Whether someone has to do something about the last answer. */
  mailFailed: boolean
  /** Without its middle. */
  name: string
  number: number
  state: InquiryState
  title: string
}

export interface InquiryConditions {
  /** Username. */
  assignee: string
  /** Both are empty for any day. */
  from: string
  search: string
  state: '' | InquiryState
  to: string
  /** Only those that nobody looks after. */
  unassigned: boolean
}

export interface InquiryPage {
  /** Whether there is any inquiry at all. */
  any: boolean
  /** Usernames of those who can look after an inquiry. */
  assignees: string[]
  inquiries: InquiryRow[]
  page: number
  pageSize: number
  people: People
  total: number
}

export interface InquiryFile {
  /** The latest first. */
  inquiries: {
    /** Without formatting, the oldest first. */
    answers: string[]
    assignee: string | null
    body: string
    createdAt: string
    email: string
    /** Names only. */
    files: string[]
    name: string
    number: number
    state: InquiryState
    title: string
  }[]
  people: People
}

export const request = requestTo('/api/inquiries')

export const inquiriesKey = ['inquiries']
export const inquiryListKey = [...inquiriesKey, 'list']

/** Only what someone has chosen. */
const given = (conditions: InquiryConditions) =>
  Object.fromEntries(Object.entries(conditions).filter(([, value]) => value))

/** The conditions are in the body, so that nobody's name ends up in a log. */
export const inquiriesQuery = (
  conditions: InquiryConditions,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<InquiryPage>('/search', 'POST', {
        conditions: given(conditions),
        page,
        pageSize,
      }),
    queryKey: [...inquiryListKey, conditions, page, pageSize],
    // Visitors write all the time.
    staleTime: 0,
  })

export const exportInquiries = (
  conditions: InquiryConditions,
  reason: ExportReason,
  reasonDetail: string,
) =>
  request<InquiryFile>('/export', 'POST', {
    conditions: given(conditions),
    reason,
    reasonDetail,
  })

export const inquiryAddress = (id: string) =>
  `${INQUIRIES_PATH}?${new URLSearchParams({ id })}`
