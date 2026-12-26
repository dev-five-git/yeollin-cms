import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { ExportReason } from '@/lib/export-reason'
import type { Names } from '@/lib/names'
import { keptWhileEditing } from '@/lib/settings'

export const MEMBERS_PATH = '/members'

export const SERVICES = ['kakao', 'naver', 'google', 'apple'] as const
/** Another service that people can sign in with. */
export type Service = (typeof SERVICES)[number]

export const STATUSES = ['active', 'restricted', 'left'] as const
export type MemberStatus = (typeof STATUSES)[number]

export const LOGINS = ['password', ...SERVICES] as const
export type LoginKind = (typeof LOGINS)[number]

/** What people sign in with besides their password. */
export type Usernames = 'chosen' | 'email'

export interface MemberKind {
  id: string
  name: string
  /** What sites know it by. */
  slug: string
}

export interface MemberRow {
  email: string | null
  /** Day on which everything about someone who left is deleted. */
  eraseOn: string | null
  id: string
  joinedAt: string
  kindId: string
  leftAt: string | null
  /** In the order in which they were added. */
  logins: Service[]
  /** Services may not tell it. */
  name: string | null
  /** Whether the person signs in with a password, or can choose one. */
  password: boolean
  phone: string | null
  signedInAt: string | null
  status: MemberStatus
  username: string | null
}

export interface MemberConditions {
  /** Both are empty for any day. */
  from: string
  kindId: string
  login: '' | LoginKind
  search: string
  status: '' | MemberStatus
  to: string
}

export interface MemberPage {
  /** Whether there is anyone at all. */
  any: boolean
  /** Whether anyone has left who is not erased yet. */
  anyLeft: boolean
  /** The first one is what new members are. */
  kinds: MemberKind[]
  /** Whether parts of names, emails, and phone numbers are hidden. */
  masked: boolean
  members: MemberRow[]
  page: number
  pageSize: number
  /** Whether people sign in with other services, or can. */
  services: boolean
  total: number
  usernames: Usernames
}

export type MemberFile = Pick<
  MemberPage,
  'kinds' | 'members' | 'services' | 'usernames'
>

export interface MemberRestriction {
  createdBy: string
  from: string
  liftedBy: string | null
  reason: string
  status: 'current' | 'lifted' | 'over'
  /** Last day, or the day on which someone ended it. Nothing without an end. */
  until: string | null
}

export interface MemberConsent {
  decidedAt: string
  decision: 'agreed' | 'refused' | 'withdrawn'
  names: Names
  version: number
}

export interface MemberNote {
  /** Username. */
  author: string
  createdAt: string
  editedAt: string | null
  id: number
  text: string
}

export interface MemberDetail {
  /** Nothing if nobody has asked yet. */
  ageCheckedAt: string | null
  /** The latest first. */
  consents: MemberConsent[]
  kind: MemberKind
  /** Every kind of the site. */
  kinds: MemberKind[]
  /** What ending the membership today would mean. Only for administrators. */
  leaving: { barredUntil: string | null; eraseOn: string | null } | null
  left: {
    at: string
    /** Nothing if the person did it, or if nobody knows who did. */
    by: string | null
    byAdmin: boolean
    reason: string | null
  } | null
  logins: { connectedAt: string; provider: Service }[]
  member: MemberRow
  /** What the person has to agree to when signing in the next time. */
  missingConsents: { names: Names; version: number }[]
  /** The oldest first. */
  notes: MemberNote[]
  /** Names of administrators by username, of those who have one. */
  people: Record<string, string>
  /** Whether an administrator entered the person. */
  registered: boolean
  /** The latest first. */
  restrictions: MemberRestriction[]
}

export interface EndedMembership {
  /** Nothing if everything about the person is deleted already. */
  eraseOn: string | null
  /** Services that did not end the connection. */
  stillConnected: Service[]
}

export const request = requestTo('/api/members')

export const membersKey = ['members']
export const memberListKey = [...membersKey, 'list']

/** Only what someone has chosen. */
const given = (conditions: MemberConditions) =>
  Object.fromEntries(Object.entries(conditions).filter(([, value]) => value))

/** The conditions are in the body, so that nobody's name ends up in a log. */
export const membersQuery = (
  conditions: MemberConditions,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<MemberPage>('/accounts/search', 'POST', {
        conditions: given(conditions),
        page,
        pageSize,
      }),
    queryKey: [...memberListKey, conditions, page, pageSize],
    // People join all the time.
    staleTime: 0,
  })

/** The activity log keeps every look, so it only asks when someone opens the page. */
export const memberQuery = (id: string) =>
  queryOptions({
    ...keptWhileEditing,
    gcTime: 0,
    queryFn: () => request<MemberDetail>(`/accounts/${encodeURIComponent(id)}`),
    queryKey: [...membersKey, 'detail', id],
    retry: false,
    staleTime: Infinity,
  })

export const exportMembers = async (
  conditions: MemberConditions,
  reason: ExportReason,
  reasonDetail: string,
) =>
  request<MemberFile>('/accounts/export', 'POST', {
    conditions: given(conditions),
    reason,
    reasonDetail,
  })

export const memberAddress = (id: string) =>
  `${MEMBERS_PATH}?${new URLSearchParams({ id })}`

export type ImportField = 'email' | 'name' | 'phone' | 'username'

/** A row of a file, with its number in Excel. */
export type ImportRow = Partial<Record<ImportField, string>> & { line: number }

export interface ImportProblem {
  field: ImportField
  line: number
  problem: 'format' | 'missing' | 'repeated' | 'taken' | 'tooLong' | 'tooShort'
  /** How many other rows have the same. */
  repeats: number | null
  /** The first other row that has the same. */
  sameAs: number | null
}

export interface MemberImport {
  /** Rows that are done. */
  checked: number
  id: string
  /** Rows whose people can be registered, or how many were. */
  people: number
  problems: ImportProblem[]
  /** Rows of people who left while they were restricted. */
  returning: number[]
  status:
    | 'checked'
    | 'checking'
    | 'failed'
    | 'outdated'
    | 'registered'
    | 'registering'
  total: number
}

export const importRulesQuery = queryOptions({
  queryFn: () =>
    request<{ hasResetUrl: boolean; mostRows: number; usernames: Usernames }>(
      '/imports',
    ),
  queryKey: [...membersKey, 'import'],
  // The settings may have changed since.
  staleTime: 0,
})
