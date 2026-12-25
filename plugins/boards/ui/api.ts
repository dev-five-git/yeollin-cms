import { queryOptions } from '@tanstack/react-query'

import { type RequestNumber, throwIfMade } from '@/lib/make-once'
import type { Names } from '@/lib/names'

export interface Category {
  id: string
  names: Names
  /** How many posts have it. Left out while there cannot be any. */
  posts?: number
}

/** What people turn on and off for a board. */
export interface BoardSwitches {
  approvalEnabled: boolean
  attachmentsEnabled: boolean
  categoriesEnabled: boolean
  periodsEnabled: boolean
  pinningEnabled: boolean
  /** Whether the public API has it. */
  public: boolean
}

export interface Board extends BoardSwitches {
  attachmentMaxMb: number
  categories: Category[]
  id: string
  inMenu: boolean
  names: Names
  oldSlugs: { slug: string; usedUntil: string }[]
  /** Left out while there cannot be any. */
  posts?: number
  /** Those that visitors see. */
  publishedPosts?: number
  /** Those that wait for approval, or were refused. */
  reviewPosts?: number
  slug: string
}

/** Whatever is left out stays as it is on the server. */
export interface BoardChanges extends Partial<BoardSwitches> {
  addCategories?: { key: string; names: Names }[]
  attachmentMaxMb?: number
  categoryOrder?: string[]
  inMenu?: boolean
  names?: Names
  rememberOldSlug?: boolean
  removeCategories?: string[]
  removeOldSlugs?: string[]
  renameCategories?: Record<string, Names>
  slug?: string
}

export class BoardError extends Error {
  constructor(
    readonly status: number,
    readonly code = '',
    /** The board that a slug still leads to. */
    readonly usedBy = '',
  ) {
    super(`boards answered ${status}`)
  }
}

async function request<T>(
  path: string,
  method = 'GET',
  body?: object,
  number?: RequestNumber,
): Promise<T> {
  const response = await fetch(`/api/boards${path}`, {
    body: body && JSON.stringify(body),
    headers: body && { 'Content-Type': 'application/json', ...number },
    method,
  })
  const answer = await response.json()
  if (!response.ok) {
    throwIfMade(answer)
    throw new BoardError(response.status, answer.code, answer.usedBy)
  }
  return answer
}

export const boardsQuery = queryOptions({
  queryFn: async () => (await request<{ boards: Board[] }>('')).boards,
  queryKey: ['boards'],
  staleTime: 0,
})

export const createBoard = (changes: BoardChanges, number: RequestNumber) =>
  request<Board>('', 'POST', changes, number)

export const changeBoard = (id: string, changes: BoardChanges) =>
  request<Board>(`/${id}`, 'PATCH', changes)

/** Puts a board right below another one, or at the top. Answers with all of them. */
export const moveBoard = async (id: string, after: string | null) =>
  (await request<{ boards: Board[] }>(`/${id}/position`, 'PUT', { after }))
    .boards

export const deleteBoard = (id: string) => request<unknown>(`/${id}`, 'DELETE')

/** Whether only one person works in the admin. Not if nobody can tell. */
export async function isAlone() {
  const response = await fetch('/api/auth/users').catch(() => null)
  if (!response?.ok) return false
  return ((await response.json()) as { total?: number }).total === 1
}
