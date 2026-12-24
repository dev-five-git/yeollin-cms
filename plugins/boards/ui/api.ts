import { queryOptions } from '@tanstack/react-query'

/** What something is called, by language. */
export type Names = Record<string, string>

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
): Promise<T> {
  const response = await fetch(`/api/boards${path}`, {
    body: body && JSON.stringify(body),
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    method,
  })
  const answer = await response.json()
  if (!response.ok) {
    throw new BoardError(response.status, answer.code, answer.usedBy)
  }
  return answer
}

export const boardsQuery = queryOptions({
  queryFn: async () => (await request<{ boards: Board[] }>('')).boards,
  queryKey: ['boards'],
  staleTime: 0,
})

export const createBoard = (changes: BoardChanges) =>
  request<Board>('', 'POST', changes)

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

/** The name in the language of the admin, or in the one that every board has. */
export const nameOf = (names: Names, locale: string, owner: string) =>
  names[locale] ?? names[owner] ?? Object.values(names)[0] ?? ''
