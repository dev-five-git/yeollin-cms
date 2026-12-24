import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import type { ExportReason } from './forms'
import { changedSettings } from './settings'

export const RECORD_KINDS = ['access', 'personal', 'change'] as const
/** Visits, the use of personal data, and changes. */
export type RecordKind = (typeof RECORD_KINDS)[number]

/** What the records of each kind can be about, in the order of the filter. */
export const AUDIT_ACTIONS = {
  access: [
    'signedIn',
    'signInFailed',
    'secondStepFailed',
    'locked',
    'addressRefused',
    'signedOut',
  ],
  change: [
    'created',
    'uploaded',
    'edited',
    'published',
    'unpublished',
    'deleted',
    'accountCreated',
    'roleChanged',
    'renamed',
    'passwordReset',
    'otpReset',
    'otpDisabled',
    'settingsChanged',
    'recovered',
  ],
  personal: ['viewed', 'downloaded', 'deleted'],
} as const satisfies Record<RecordKind, readonly string[]>
export type AuditAction = (typeof AUDIT_ACTIONS)[RecordKind][number]

export interface AuditRecord {
  /** Null for events that the activity log has no words for. */
  action: AuditAction | null
  /** Username. Null for the server, and for visits of nobody known. */
  actor: string | null
  /** Null for the server and for records from before it was kept. */
  address: string | null
  createdAt: string
  id: number
  name: string
  payload: Record<string, unknown>
}

/** Names by username. Null for accounts without a name. */
export type People = Record<string, string | null>

export interface AuditConditions {
  action: '' | AuditAction
  actor: string
  from: string
  kind: RecordKind
  search: string
  to: string
}

export interface AuditPage {
  accessYears: number
  changeYears: number
  events: AuditRecord[]
  page: number
  pageSize: number
  people: People
  total: number
}

export interface Retention {
  /** For visits and the use of personal data. */
  accessYears: number
  changeYears: number
}

async function request<T>(
  path: string,
  {
    body,
    method,
    signal,
  }: { body?: object; method?: string; signal?: AbortSignal } = {},
): Promise<T> {
  const response = await fetch(`/api/audit-log${path}`, {
    body: body && JSON.stringify(body),
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    method,
    signal,
  })
  if (!response.ok) throw new Error(`audit-log answered ${response.status}`)
  return response.json()
}

const auditKey = ['audit-log'] as const
export const auditListKey = [...auditKey, 'list'] as const

/** Only the conditions that are set. */
const given = (conditions: AuditConditions) =>
  Object.fromEntries(Object.entries(conditions).filter(([, value]) => value))

export const auditQuery = (
  conditions: AuditConditions,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        ...given(conditions),
        page: String(page),
        pageSize: String(pageSize),
      })
      return request<AuditPage>(`?${query}`)
    },
    queryKey: [...auditListKey, conditions, page, pageSize],
    // Something new happens all the time.
    staleTime: 0,
  })

export const exportRecords = (
  conditions: AuditConditions,
  reason: ExportReason,
  reasonDetail: string,
  signal: AbortSignal,
) =>
  request<{ events: AuditRecord[]; people: People }>('/export', {
    body: { ...given(conditions), reason, reasonDetail },
    method: 'POST',
    signal,
  })

export const retentionQuery = queryOptions({
  queryFn: () => request<Retention>('/settings'),
  queryKey: [...auditKey, 'settings'],
})

/** Keeps what someone else changed since the settings were `opened`. */
export const saveRetention = (opened: Retention, now: Retention) =>
  request<Retention>('/settings', {
    body: changedSettings(opened, now),
    method: 'PATCH',
  })

/** How many records these times would delete at once. */
export const countExpiring = async ({ accessYears, changeYears }: Retention) =>
  (
    await request<{ records: number }>(
      `/expiring?accessYears=${accessYears}&changeYears=${changeYears}`,
    )
  ).records
