import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { type RequestNumber, throwIfMade } from '@/lib/make-once'

/** What someone chooses about a redirect. */
export interface RedirectDraft {
  destinationPath: string
  enabled: boolean
  sourcePath: string
}

export interface Redirect extends RedirectDraft {
  id: string
}

export interface RedirectConditions {
  page: number
  pageSize: number
  search: string
}

export class RedirectError extends Error {
  constructor(
    readonly status: number,
    readonly code = '',
    /** The old address of another redirect that stands in the way. */
    readonly usedBy = '',
  ) {
    super(`redirects answered ${status}`)
  }
}

async function request<T>(
  path: string,
  method = 'GET',
  body?: object,
  number?: RequestNumber,
): Promise<T> {
  const response = await fetch(`/api/redirects${path}`, {
    body: body && JSON.stringify(body),
    headers: body && { 'Content-Type': 'application/json', ...number },
    method,
  })
  const answer = await response.json()
  if (!response.ok) {
    throwIfMade(answer)
    throw new RedirectError(response.status, answer.code, answer.usedBy)
  }
  return answer
}

export const redirectListKey = ['redirects']

export const redirectsQuery = ({
  page,
  pageSize,
  search,
}: RedirectConditions) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        page: String(page),
        pageSize: String(pageSize),
      })
      if (search) query.set('search', search)
      return request<{ redirects: Redirect[]; total: number }>(`?${query}`)
    },
    queryKey: [...redirectListKey, { page, pageSize, search }],
    staleTime: 0,
  })

export const createRedirect = (draft: RedirectDraft, number: RequestNumber) =>
  request<Redirect>('', 'POST', draft, number)

/** Whatever is left out stays as it is on the server. */
export const changeRedirect = (id: string, changes: Partial<RedirectDraft>) =>
  request<Redirect>(`/${id}`, 'PATCH', changes)

export const deleteRedirect = (id: string) =>
  request<unknown>(`/${id}`, 'DELETE')
