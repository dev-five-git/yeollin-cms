import { queryOptions } from '@tanstack/react-query'

import { keptWhileEditing } from '@/lib/settings'

import { inquiriesKey, request } from './api'

/** The server refuses more. */
export const MOST = { addresses: 10, details: 5_000, label: 200 }

/** What visitors have to agree to. */
export interface Consent {
  details: string
  /** Next to the box that they tick. */
  label: string
}

export interface Settings {
  /** By the code of the language. Those that nobody has written are not there. */
  consents: Record<string, Consent>
  /** Addresses that hear of every new inquiry. */
  notify: string[]
}

export interface FirstConsents {
  /** The text of each language until someone writes another one. */
  first: Record<string, Consent>
  /** How long inquiries stay once they are done. Nothing if until someone deletes them. */
  months: number | null
}

export const SETTINGS_PATH = '/api/inquiries/settings'

export const settingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<Settings>('/settings'),
  queryKey: [...inquiriesKey, 'settings'],
  staleTime: 0,
})

export const firstConsentsQuery = queryOptions({
  queryFn: () => request<FirstConsents>('/consents'),
  queryKey: [...inquiriesKey, 'consents'],
  // Someone may have chosen another period.
  staleTime: 0,
})
