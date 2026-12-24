import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import type { ContentEntry } from '@/lib/content'

export const PAGE_SIZE = 20
/** Shorter words are part of nearly every text. */
export const MIN_LETTERS = 2

export interface SearchConditions {
  /** Code of the one language to look in. Empty for all. */
  language: string
  page: number
  q: string
  status: '' | ContentEntry['status']
}

export interface SearchResult {
  collection: string
  /** Plain text around what was found. */
  excerpt: string
  id: string
  /** Where it was found. The title and the excerpt are in the first one. */
  languages: string[]
  status: ContentEntry['status']
  /** Empty for a draft without a title. */
  title: string
  updatedAt: string
}

export const longEnough = (q: string) => [...q].length >= MIN_LETTERS

export const searchQuery = (conditions: SearchConditions) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: async () => {
      const { language, page, q, status } = conditions
      const query = new URLSearchParams({
        page: String(page),
        pageSize: String(PAGE_SIZE),
        q,
      })
      if (status) query.set('status', status)
      if (language) query.set('language', language)
      const response = await fetch(`/api/search?${query}`)
      if (!response.ok) throw new Error(`search answered ${response.status}`)
      const found: { results: SearchResult[]; total: number } =
        await response.json()
      // The results stay on the page until those of the next words are there.
      return { ...found, q }
    },
    queryKey: ['search', conditions],
    // Things change on every other screen.
    staleTime: 0,
  })
