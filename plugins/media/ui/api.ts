import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import type { FileKind } from '@/lib/files'
import { keptWhileEditing, saveSettings } from '@/lib/settings'
import { uploadFile } from '@/lib/upload'

export const MEDIA_API = '/api/media'

export interface MediaItem {
  /** Describes an image. Offered where the image is put into content. */
  altText: string
  createdAt: string
  id: string
  mimeType: string
  originalName: string
  /** What content stores, such as `media:0123…`. */
  reference: string
  sizeBytes: number
  uploadedBy: string
  url: string
}

export interface MediaPage {
  /** Largest document. */
  maxDocumentMegabytes: number
  /** Largest image. */
  maxUploadMegabytes: number
  media: MediaItem[]
  pageSize: number
  total: number
  totalBytes: number
}

/** What the site asks of files. */
interface MediaRules {
  /** Whether content needs a description of its image to be public. */
  altTextRequired: boolean
}

export interface MediaSettings extends MediaRules {
  maxDocumentMegabytes: number
  maxUploadMegabytes: number
}

/** The most that the settings can allow. The server refuses more. */
export const MOST_MEGABYTES: Record<FileKind, number> = {
  document: 50,
  image: 10,
}

/** An entry that refers to a file. */
export interface MediaUse {
  collection: string
  id: string
  title: string
}

const mediaKey = ['media']
/** Every page of the list, whatever its conditions. */
export const mediaListKey = [...mediaKey, 'list']

export class MediaError extends Error {
  /** The status is 0 if the server could not be reached. */
  constructor(readonly status: number) {
    super(`media answered ${status}`)
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${MEDIA_API}${path}`, init)
  if (!response.ok) throw new MediaError(response.status)
  return response.json()
}

export const mediaQuery = (conditions: {
  kind: FileKind | ''
  page: number
  pageSize: number
  search: string
}) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        page: String(conditions.page),
        pageSize: String(conditions.pageSize),
      })
      if (conditions.kind) query.set('kind', conditions.kind)
      if (conditions.search) query.set('search', conditions.search)
      return request<MediaPage>(`?${query}`)
    },
    queryKey: [...mediaListKey, conditions],
  })

export const mediaRulesQuery = queryOptions({
  queryFn: () => request<MediaRules>('/rules'),
  queryKey: [...mediaKey, 'rules'],
})

/** Only for administrators who may change them. */
export const mediaSettingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<MediaSettings>('/settings'),
  queryKey: [...mediaKey, 'settings'],
})

export const saveMediaSettings = (opened: MediaSettings, now: MediaSettings) =>
  saveSettings(`${MEDIA_API}/settings`, opened, now)

export const mediaInfoQuery = (reference: string) =>
  queryOptions({
    queryFn: () => request<MediaItem>(`/${reference.replace(/^media:/, '')}`),
    queryKey: [...mediaKey, 'info', reference],
    retry: (failures, cause) =>
      !(cause instanceof MediaError && cause.status === 404) && failures < 2,
    staleTime: Infinity,
  })

export const mediaUsesQuery = (id: string) =>
  queryOptions({
    queryFn: async () =>
      (await request<{ uses: MediaUse[] }>(`/${id}/uses`)).uses,
    queryKey: [...mediaKey, 'uses', id],
    // Someone may have used the file a moment ago.
    staleTime: 0,
  })

export const describeMedia = (id: string, altText: string) =>
  request<MediaItem>(`/${id}`, {
    body: JSON.stringify({ altText }),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })

export const deleteMedia = (id: string) =>
  request<unknown>(`/${id}`, { method: 'DELETE' })

export const uploadMedia = (file: File) =>
  uploadFile<MediaItem>(MEDIA_API, file)

const MIME_NAMES: Record<string, string> = {
  'application/hwp+zip': 'HWPX',
  'application/pdf': 'PDF',
  'application/vnd.hancom.hwp': 'HWP',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation':
    'PPTX',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet': 'XLSX',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document':
    'DOCX',
  'image/gif': 'GIF',
  'image/jpeg': 'JPG',
  'image/png': 'PNG',
  'image/svg+xml': 'SVG',
  'image/webp': 'WEBP',
}

export const isImage = ({ mimeType }: Pick<MediaItem, 'mimeType'>) =>
  mimeType.startsWith('image/')

export const formatOf = ({ mimeType }: Pick<MediaItem, 'mimeType'>) =>
  MIME_NAMES[mimeType] ?? ''

/** Browsers show these themselves and save the others. */
export const opensInBrowser = (item: Pick<MediaItem, 'mimeType'>) =>
  isImage(item) || item.mimeType === 'application/pdf'
