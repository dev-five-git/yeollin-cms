import { queryOptions } from '@tanstack/react-query'

import { keptWhileEditing } from '@/lib/settings'

import { membersKey, request, type Service, type Usernames } from './api'

/** The server refuses more. */
export const MOST_KINDS = 50

export interface Settings {
  /** Whether the list hides parts of names, emails, and phone numbers. */
  maskList: boolean
  passwordSignUp: boolean
  /** Page of the site where people choose another password. */
  resetUrl: string
  /** Pages of the site that people come back to from a service. */
  returnUrls: string[]
  /** Those that people can join with. */
  services: Service[]
  usernames: Usernames
}

export interface MemberService {
  /** Where the service sends people back to. Nothing before it is saved. */
  callback: string | null
  /** Nothing until someone has entered it. */
  clientId: string | null
  /** Only for Apple, like the one of the team. */
  keyId: string | null
  /** People who sign in with it. */
  members: number
  /** Whether the secret has to be entered again, as nobody can read it anymore. */
  needsSecret: boolean
  savedAt: string | null
  /** Username. */
  savedBy: string | null
  service: Service
  teamId: string | null
}

export interface ServiceList {
  /** Behind the address of the admin and before the name of the service. */
  callbackPath: string
  /** People who sign in with a password. */
  passwordMembers: number
  /** Names of those who have saved them, by username. */
  people: Record<string, string>
  services: MemberService[]
}

export interface KindSetting {
  id: string
  /** Whether someone is of it who has left and is not erased yet, too. */
  inUse: boolean
  isDefault: boolean
  members: number
  name: string
  slug: string
}

const settingsKey = [...membersKey, 'settings']

export const settingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<Settings>('/settings'),
  queryKey: settingsKey,
})

export const servicesQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<ServiceList>('/services'),
  queryKey: [...settingsKey, 'services'],
})

export const kindsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: async () =>
    (await request<{ kinds: KindSetting[] }>('/kinds')).kinds,
  queryKey: [...settingsKey, 'kinds'],
})
