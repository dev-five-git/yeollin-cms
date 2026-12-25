import { queryOptions } from '@tanstack/react-query'

import { type RequestNumber, throwIfMade } from '@/lib/make-once'

export type Role = 'admin' | 'user'

export interface Administrator {
  id: number
  /** Null if it is not known, for people who joined before it was recorded. */
  lastSignInAt: string | null
  name: string | null
  otpEnabled: boolean
  role: Role
  /** Until when the password is a temporary one, if it still is. */
  temporaryPasswordUntil: string | null
  username: string
}

/** Told once. The server does not know the password afterwards. */
export interface TemporaryPassword {
  temporaryPassword: string
  user: Administrator
}

export class AdministratorError extends Error {
  constructor(
    readonly status: number,
    readonly code?: string,
  ) {
    super(`users answered ${status}`)
  }
}

async function request<T>(
  path: string,
  method = 'GET',
  body?: object,
  number?: RequestNumber,
): Promise<T> {
  const response = await fetch(`/api/auth/users${path}`, {
    body: body && JSON.stringify(body),
    headers: body && { 'Content-Type': 'application/json', ...number },
    method,
  })
  const answer = await response.json()
  if (!response.ok) {
    throwIfMade(answer)
    throw new AdministratorError(response.status, answer.code)
  }
  return answer
}

export const administratorsQuery = queryOptions({
  queryFn: async () => (await request<{ users: Administrator[] }>('')).users,
  queryKey: ['auth', 'users'],
  // People sign in all the time.
  staleTime: 0,
})

/** The server goes on by itself with one whose answer got lost, for the password in it. */
export const createAdministrator = (
  account: { name: string; role: Role; username: string },
  number: RequestNumber,
) => request<TemporaryPassword>('', 'POST', account, number)

export const changeRole = (id: number, role: Role) =>
  request<Administrator>(`/${id}`, 'PATCH', { role })

export const resetPassword = (id: number) =>
  request<TemporaryPassword>(`/${id}/password`, 'POST')

export const resetTwoStep = (id: number) =>
  request<Administrator>(`/${id}/otp`, 'DELETE')

export const deleteAdministrator = (id: number) =>
  request<unknown>(`/${id}`, 'DELETE')
