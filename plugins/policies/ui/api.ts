import { queryOptions } from '@tanstack/react-query'

import type { EntryItem } from '@/components/entry/EntryEditor'
import { requestTo } from '@/components/entry/request'
import { contentKey, type LanguageState } from '@/lib/content'
import type { Names } from '@/lib/names'
import type { RichText } from '@/lib/rich-text'

export const POLICIES_PATH = '/policies'

/** `draft` has no day yet, and `planned` waits for it. */
export type PolicyStatus = 'draft' | 'inForce' | 'past' | 'planned'

export interface VersionSummary {
  /** Username. */
  author: string
  /** First day in force, such as 2026-11-15. */
  effectiveOn: string | null
  /** Last day in force. */
  endedOn: string | null
  id: string
  languages: { locale: string; state: LanguageState }[]
  number: number
  status: PolicyStatus
}

export interface PolicyKind {
  id: string
  inForce: VersionSummary | null
  names: Names
  /** The version that someone is writing, or that waits for its day. */
  next: VersionSummary | null
  slug: string
  /** How many versions have taken effect. */
  started: number
}

export interface PolicyFields {
  body: RichText
}

export interface Version extends EntryItem {
  /** Whether people have to agree again, where a plugin asks them. */
  asksAgain?: boolean
  effectiveOn: string | null
  endedOn: string | null
  fields: PolicyFields
  kindId: string
  number: number
  /** Languages that the site shows now. */
  publicIn: string[]
  /** Languages that sites had it in when it ended. */
  shownIn: string[]
  status: PolicyStatus
}

export const request = requestTo('/api/policies')
export const versionRequest = requestTo('/api/policies/versions')

const policiesKey = [...contentKey, 'policies']

export const policiesQuery = queryOptions({
  queryFn: async () => (await request<{ policies: PolicyKind[] }>('')).policies,
  queryKey: [...policiesKey, 'list'],
  // A day may have come since.
  staleTime: 0,
})

export const versionQuery = (id: string) =>
  queryOptions({
    gcTime: 0,
    queryFn: () => versionRequest<Version>(`/${id}`),
    queryKey: [...policiesKey, 'version', id],
    retry: false,
    staleTime: 0,
  })

export interface VersionPage {
  page: number
  pageSize: number
  total: number
  versions: VersionSummary[]
}

/** Versions that have taken effect, the latest first. */
export const versionsQuery = (
  kind: string,
  /** Only those before the version with this number. */
  before: number,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    queryFn: () =>
      versionRequest<VersionPage>(
        `?${new URLSearchParams({
          before: String(before),
          kind,
          page: String(page),
          pageSize: String(pageSize),
        })}`,
      ),
    queryKey: [...policiesKey, 'versions', kind, before, page, pageSize],
  })

export const isStarted = (status: PolicyStatus) =>
  status === 'inForce' || status === 'past'

/** Of the next version. One that was deleted before its day leaves no gap. */
export const nextNumber = ({ inForce }: PolicyKind) =>
  (inForce?.number ?? 0) + 1

/** Where to read or write a version. */
export const versionAddress = (id: string) =>
  `${POLICIES_PATH}?${new URLSearchParams({ edit: id })}`

/** Where to write another version, which begins with `from` if there is any. */
export const newAddress = (kind: string, from?: string) =>
  `${POLICIES_PATH}?${new URLSearchParams({
    edit: 'new',
    kind,
    ...(from && { from }),
  })}`

/** What people see first of a kind. */
export const addressOf = ({ id, inForce, next }: PolicyKind) => {
  const version = next ?? inForce
  return version ? versionAddress(version.id) : newAddress(id)
}
