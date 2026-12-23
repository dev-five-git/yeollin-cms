import { keepPreviousData, queryOptions } from '@tanstack/react-query'

export interface MediaItem {
  id: string
  originalName: string
  /** What content stores, such as `media:0123…`. */
  reference: string
  url: string
}

interface MediaPage {
  maxUploadMegabytes: number
  media: MediaItem[]
  pageSize: number
  total: number
}

export const mediaQuery = (search: string, page: number) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: async (): Promise<MediaPage> => {
      const query = new URLSearchParams({ page: String(page), pageSize: '12' })
      if (search) query.set('search', search)
      const response = await fetch(`/api/media?${query}`)
      if (!response.ok) throw new Error(`media answered ${response.status}`)
      return response.json()
    },
    queryKey: ['media', search, page],
  })

export async function uploadMedia(file: File): Promise<MediaItem> {
  const body = new FormData()
  body.set('file', file)
  const response = await fetch('/api/media', { body, method: 'POST' })
  if (!response.ok) throw new Error(`media answered ${response.status}`)
  return response.json()
}
