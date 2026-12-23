'use client'

import { queryOptions, useQueryClient } from '@tanstack/react-query'

import { currentUserQuery } from './session'

export interface Enrollment {
  enrollment: string
  secret: string
}

export type PasswordRefusal = 'failed' | 'locked' | 'mismatch'

type Answer<T> = { data: T } | { refusal: PasswordRefusal | 'code' }

async function post<T>(path: string, body: unknown): Promise<Answer<T>> {
  try {
    const response = await fetch(`/api/auth/otp${path}`, {
      body: JSON.stringify(body),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    })
    const answer = await response.json()
    if (response.ok) return { data: answer }
    if (response.status === 429) return { refusal: 'locked' }
    if (answer.code === 'OTP_INVALID') return { refusal: 'code' }
    if (answer.code === 'INVALID_CREDENTIALS') return { refusal: 'mismatch' }
    // Any other 401 is this session ending.
    if (response.status === 401) window.location.reload()
    return { refusal: 'failed' }
  } catch {
    return { refusal: 'failed' }
  }
}

/** Ask for a secret to put in the app. The password is for replacing one. */
export const startEnrollment = (currentPassword?: string) =>
  post<Enrollment>('/start', { currentPassword })

export const confirmEnrollment = (
  enrollment: string,
  code: string,
  currentPassword?: string,
) =>
  post<{ recoveryCodes: string[] }>('', { code, currentPassword, enrollment })

export const turnOff = (currentPassword: string) =>
  post<unknown>('/disable', { currentPassword })

/** Secret for a first connection. Kept as is while the page stays open. */
export const enrollmentQuery = queryOptions({
  gcTime: 0,
  queryFn: async () => {
    const answer = await startEnrollment()
    if ('refusal' in answer) throw new Error(answer.refusal)
    return answer.data
  },
  queryKey: ['auth', 'otp', 'enrollment'],
  // Looking at the phone and back must not swap the QR code.
  refetchOnReconnect: false,
  refetchOnWindowFocus: false,
  staleTime: Infinity,
})

/** Read the account again after two-step verification was turned on or off. */
export function useRefreshCurrentUser() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries(currentUserQuery)
}

/** Address an authenticator app reads from the QR code. */
export function otpAddress(site: string, username: string, secret: string) {
  // A colon separates the two names, so neither may contain one.
  const [issuer, account] = [site, username].map((name) =>
    encodeURIComponent(name.replaceAll(':', ' ')),
  )
  return `otpauth://totp/${issuer}:${account}?secret=${secret}&issuer=${issuer}`
}

/** Local calendar date such as 2026-12-23. */
export const isoDate = (value: string) =>
  new Date(value).toLocaleDateString('sv-SE')
