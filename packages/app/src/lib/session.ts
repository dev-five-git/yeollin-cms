'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'

import { resetMockApi } from './mock-api'

export const DEMO_MODE = import.meta.env.VITE_YEOLLIN_DEMO === 'true'

export interface CurrentUser {
  name?: string | null
  role: string
  username: string
}

const currentUserQuery = queryOptions({
  queryFn: async (): Promise<CurrentUser> => {
    const response = await fetch('/api/auth/me')
    if (!response.ok) throw new Error(`auth/me answered ${response.status}`)
    return response.json()
  },
  queryKey: ['auth', 'me'],
})

/** The signed-in account, or undefined until it is known. */
export function useCurrentUser(): CurrentUser | undefined {
  return useQuery(currentUserQuery).data
}

const REFRESH_TOKEN_MAX_AGE = 60 * 60 * 24 * 7

export interface Tokens {
  access_token: string
  expires_in: number
  refresh_token: string
}

export function storeTokens(tokens: Tokens) {
  document.cookie = `access_token=${tokens.access_token}; path=/; max-age=${tokens.expires_in}; samesite=lax`
  document.cookie = `refresh_token=${tokens.refresh_token}; path=/; max-age=${REFRESH_TOKEN_MAX_AGE}; samesite=lax`
}

function readCookie(name: string): string | undefined {
  return document.cookie
    .split('; ')
    .find((pair) => pair.startsWith(`${name}=`))
    ?.slice(name.length + 1)
}

/** End the session on the server as well, so a copied token stops working. */
export async function signOut() {
  if (DEMO_MODE) {
    resetMockApi()
    window.location.reload()
    return
  }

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
  // A full load drops everything the previous account left in memory.
  window.location.assign('/signin')
}
