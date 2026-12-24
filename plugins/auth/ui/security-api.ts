import { queryOptions } from '@tanstack/react-query'

import type { SettingChanges } from '@/lib/settings'

/** An address, or a range of them, that administrators may sign in from. */
export interface AllowedAddress {
  /** Whose it is. */
  note: string
  range: string
}

export interface SecuritySettings {
  allowedAddresses: AllowedAddress[]
  /** Minutes without use before people are signed out. */
  idleMinutes: number
  /** Whether only `allowedAddresses` may use the admin. */
  limitAddresses: boolean
  lockMinutes: number
  /** Wrong passwords or codes before signing in is locked. */
  maxFailures: number
  /** Everyone needs two-step verification from their next sign-in on. */
  requireOtp: boolean
}

interface AccessSecurity {
  /** How many people have not set up two-step verification. */
  accountsWithoutOtp: number
  settings: SecuritySettings
  /** Address that the server sees this browser at. */
  yourAddress: string
}

export const LOCK_MINUTES = [5, 10, 30, 60]
export const IDLE_MINUTES = [10, 20, 30, 60]
export const FAILURES = { least: 3, most: 10 }
export const MOST_ADDRESSES = 100
export const MOST_NOTE_CHARACTERS = 100

const PATH = '/api/auth/security'

export const securityQuery = queryOptions({
  queryFn: async (): Promise<AccessSecurity> => {
    const response = await fetch(PATH)
    if (!response.ok) throw new Error(`security answered ${response.status}`)
    return response.json()
  },
  queryKey: ['auth', 'security'],
})

/**
 * Takes only what is different, from `changedSettings`.
 *
 * Answers `lockedOut` and saves nothing if this browser could not use the admin
 * anymore, unless `lockMeOut` says that this is meant, and `empty` if nobody could.
 * The server looks at the list with what others changed in the meantime.
 */
export async function saveSecurity(
  settings: SettingChanges,
  lockMeOut: boolean,
): Promise<'empty' | 'lockedOut' | AccessSecurity> {
  const response = await fetch(PATH, {
    body: JSON.stringify({ lockMeOut, settings }),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })
  const answer = await response.json()
  if (response.ok) return answer
  if (answer.code === 'OWN_ADDRESS_NOT_ALLOWED') return 'lockedOut'
  if (answer.code === 'NO_ALLOWED_ADDRESS') return 'empty'
  throw new Error(`security answered ${response.status}`)
}
