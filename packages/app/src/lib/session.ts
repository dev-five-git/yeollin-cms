'use client'

import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'

import { type Ending, markEnded, markRenewed, markUsed } from './activity'
import { type Locale, setLocale } from './locale'
import type { Lock } from './lock'
import { forgetSetup, keepSetup, keptSetup } from './otp-setup'
import type { Enrollment } from './two-step'

export const DEMO_MODE = import.meta.env.VITE_YEOLLIN_DEMO === 'true'

export interface CurrentUser {
  /** How long the page may sit unused. Absent in the demo. */
  idleTimeoutSeconds?: number
  locale?: Locale | null
  name?: string | null
  /** When two-step verification was turned on, if it is. */
  otpEnabledAt?: string | null
  /** Everyone needs two-step verification, so it cannot be turned off. */
  otpRequired?: boolean
  /** If the app no longer works, as the server has another signing key. */
  recoveryCodesLeft?: null | number
  role: string
  username: string
}

class SignedOutError extends Error {}

export const currentUserQuery = queryOptions({
  queryFn: async (): Promise<CurrentUser> => {
    const response = await fetch('/api/auth/me')
    if (response.status === 401) throw new SignedOutError()
    if (!response.ok) throw new Error(`auth/me answered ${response.status}`)
    return response.json()
  },
  queryKey: ['auth', 'me'],
  // Asking again does not sign anyone in.
  retry: (failures, error) =>
    !(error instanceof SignedOutError) && failures < 3,
})

/** The signed-in account, or undefined until it is known. */
export function useCurrentUser(): CurrentUser | undefined {
  return useQuery(currentUserQuery).data
}

/** Switch the interface language here and on the account's other devices. */
export function useSwitchLocale() {
  const queryClient = useQueryClient()
  const { mutate } = useMutation({
    mutationFn: async (locale: Locale) => {
      const response = await fetch('/api/auth/me', {
        body: JSON.stringify({ locale }),
        headers: { 'Content-Type': 'application/json' },
        method: 'PATCH',
      })
      if (!response.ok) throw new Error(`auth/me answered ${response.status}`)
    },
  })

  return (locale: Locale) => {
    // This browser switches at once, even when the account cannot be saved.
    setLocale(locale)
    queryClient.setQueryData(currentUserQuery.queryKey, (user) =>
      user ? { ...user, locale } : user,
    )
    mutate(locale)
  }
}

/** Save the name of the signed-in person, and show it everywhere at once. */
export function useRename() {
  const queryClient = useQueryClient()
  return async (name: string) => {
    const response = await fetch('/api/auth/me', {
      body: JSON.stringify({ name }),
      headers: { 'Content-Type': 'application/json' },
      method: 'PATCH',
    })
    if (!response.ok) throw new Error(`auth/me answered ${response.status}`)
    // An answer that is still on its way has the name from before.
    await queryClient.cancelQueries(currentUserQuery)
    if (queryClient.getQueryData(currentUserQuery.queryKey))
      queryClient.setQueryData(currentUserQuery.queryKey, (user) =>
        user ? { ...user, name } : user,
      )
    else await queryClient.invalidateQueries(currentUserQuery)
  }
}

export type PasswordChange =
  'changed' | 'failed' | 'mismatch' | 'refused' | Lock

export async function changePassword(
  currentPassword: string,
  newPassword: string,
): Promise<PasswordChange> {
  try {
    const response = await fetch('/api/auth/password', {
      body: JSON.stringify({ currentPassword, newPassword }),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    })
    if (response.ok) {
      storeTokens((await response.json()) as Tokens)
      return 'changed'
    }
    if (response.status === 429) return (await response.json()) as Lock
    if (response.status === 400) return 'refused'
    if (response.status !== 401) return 'failed'

    const { code } = (await response.json()) as { code?: string }
    return code === 'INVALID_CREDENTIALS' ? 'mismatch' : 'failed'
  } catch {
    return 'failed'
  }
}

export interface Credentials {
  /** Replaces a temporary password. */
  newPassword?: string
  password: string
  username: string
}

export type SecondStep =
  /** Connects an app. With a recovery code if it takes the place of another one. */
  | { enrollment: string; otpCode: string; recoveryCode?: string }
  | { otpCode: string }
  | { recoveryCode: string }

export type SignInResult =
  | { address: string; status: 'addressRefused' }
  | { lock: Lock; status: 'codeLocked' | 'locked' }
  | { remaining: number; status: 'codeInvalid' }
  | { enrollment: Enrollment; status: 'setupRequired' }
  /** With recovery codes if this also connected an app. */
  | { recoveryCodes?: string[]; status: 'signedIn' }
  /** The app shows codes that the server cannot check, so it takes a recovery code. */
  | { status: 'codeDisconnected' }
  | { status: 'codeRequired' | 'passwordRefused' | 'passwordRequired' }
  | { status: 'failed' | 'invalid' | 'restoring' | 'temporaryExpired' }

export async function signIn(
  credentials: Credentials,
  secondStep?: SecondStep,
): Promise<SignInResult> {
  try {
    const response = await fetch('/api/auth/login', {
      body: JSON.stringify({
        enrollment: keptSetup(credentials.username),
        ...credentials,
        ...secondStep,
      }),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    })
    if (response.ok) {
      const tokens = (await response.json()) as Tokens
      storeTokens(tokens)
      markUsed()
      forgetSetup()
      return { recoveryCodes: tokens.recovery_codes, status: 'signedIn' }
    }
    if (response.status === 503) {
      const { code } = (await response.json()) as { code?: string }
      return { status: code === 'RESTORING' ? 'restoring' : 'failed' }
    }
    if (response.status === 400 && credentials.newPassword !== undefined)
      return { status: 'passwordRefused' }
    if (![401, 403, 429].includes(response.status)) return { status: 'failed' }

    const answer = (await response.json()) as Enrollment &
      Lock & {
        address?: string
        code?: string
        remainingAttempts?: number
      }
    if (response.status === 429) {
      return {
        lock: answer,
        status: answer.code === 'OTP_LOCKED' ? 'codeLocked' : 'locked',
      }
    }
    if (response.status === 403) {
      return answer.code === 'ADDRESS_NOT_ALLOWED'
        ? { address: answer.address ?? '', status: 'addressRefused' }
        : { status: 'failed' }
    }
    if (answer.code === 'OTP_REQUIRED') return { status: 'codeRequired' }
    if (answer.code === 'OTP_DISCONNECTED')
      return { status: 'codeDisconnected' }
    if (answer.code === 'OTP_SETUP_REQUIRED') {
      keepSetup(credentials.username, answer.enrollment)
      return { enrollment: answer, status: 'setupRequired' }
    }
    if (answer.code === 'PASSWORD_CHANGE_REQUIRED')
      return { status: 'passwordRequired' }
    if (answer.code === 'TEMPORARY_PASSWORD_EXPIRED')
      return { status: 'temporaryExpired' }
    if (answer.code === 'OTP_INVALID')
      return { remaining: answer.remainingAttempts ?? 0, status: 'codeInvalid' }
    return { status: 'invalid' }
  } catch {
    return { status: 'failed' }
  }
}

const REFRESH_TOKEN_MAX_AGE = 60 * 60 * 24 * 7

export interface Tokens {
  access_token: string
  expires_in: number
  recovery_codes?: string[]
  refresh_token: string
}

export function storeTokens(tokens: Tokens) {
  markRenewed()
  document.cookie = `access_token=${tokens.access_token}; path=/; max-age=${tokens.expires_in}; samesite=lax`
  document.cookie = `refresh_token=${tokens.refresh_token}; path=/; max-age=${REFRESH_TOKEN_MAX_AGE}; samesite=lax`
}

function readCookie(name: string): string | undefined {
  return document.cookie
    .split('; ')
    .find((pair) => pair.startsWith(`${name}=`))
    ?.slice(name.length + 1)
}

/** Extend the session while it is in use. False once it has ended. */
export async function renewSession(): Promise<boolean> {
  const refreshToken = readCookie('refresh_token')
  if (!refreshToken) return false

  const response = await fetch('/api/auth/refresh', {
    body: JSON.stringify({ refresh_token: refreshToken }),
    headers: { 'Content-Type': 'application/json' },
    method: 'POST',
  })
  if (response.ok) {
    storeTokens((await response.json()) as Tokens)
    return true
  }
  if (response.status !== 401) throw new Error(`refresh: ${response.status}`)

  // Another tab may have used the same token first. Its new one arrives here
  // with the shared cookie.
  await new Promise((resolve) => setTimeout(resolve, 1000))
  return readCookie('refresh_token') !== refreshToken
}

/** End the session on the server as well, so a copied token stops working. */
export async function signOut() {
  if (DEMO_MODE) {
    // The demo starts from the beginning whenever it is loaded.
    window.location.reload()
    return
  }
  await dropSession('signedOut')
  goToSignIn('signedOut')
}

/** Leave a session that ran out or was revoked. */
export async function leaveExpiredSession() {
  await dropSession('expired')
  goToSignIn('expired')
}

/** Leave because the server goes back to a backup, which ends every session. */
export async function leaveForRestore(ending: 'restored' | 'restoring') {
  if (DEMO_MODE) {
    window.location.reload()
    return
  }
  await dropSession(ending)
  goToSignIn(ending)
}

/** Leave because this address may not use the admin anymore. */
export const leaveRefusedAddress = (address: string) =>
  openSignIn(new URLSearchParams({ address, reason: 'address' }))

/** Tells the page that it is about to be replaced by the sign-in page. */
export const SIGNING_OUT = 'yeollin:signing-out'

/**
 * Show the sign-in page. It explains itself, and after an expired session it leads back to
 * this page.
 */
export function goToSignIn(ending: Ending) {
  const { pathname, search } = window.location
  const query = new URLSearchParams()
  if (ending !== 'signedOut') query.set('reason', ending)
  if (ending === 'expired' && pathname !== '/') {
    query.set('next', pathname + search)
  }
  openSignIn(query)
}

/** A full load drops everything the previous account left in memory. */
function openSignIn(query: URLSearchParams) {
  window.dispatchEvent(new Event(SIGNING_OUT))
  window.location.assign(`/signin${query.size ? `?${query}` : ''}`)
}

async function dropSession(ending: Ending) {
  const refreshToken = readCookie('refresh_token')
  if (refreshToken) {
    await fetch('/api/auth/logout', {
      body: JSON.stringify({ refresh_token: refreshToken }),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    }).catch(() => undefined)
  }
  document.cookie = 'access_token=; path=/; max-age=0'
  document.cookie = 'refresh_token=; path=/; max-age=0'
  markEnded(ending)
}
