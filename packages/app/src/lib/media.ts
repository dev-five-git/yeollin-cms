import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { whileUploading } from './activity'
import { DEMO_MODE } from './session'
import { changedSettings } from './settings'

export type MediaKind = 'document' | 'image'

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
export const MOST_MEGABYTES: Record<MediaKind, number> = {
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
  const response = await fetch(`/api/media${path}`, init)
  if (!response.ok) throw new MediaError(response.status)
  return response.json()
}

export const mediaQuery = (conditions: {
  kind: MediaKind | ''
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
  queryFn: () => request<MediaSettings>('/settings'),
  queryKey: [...mediaKey, 'settings'],
})

/** Keeps what someone else changed since the settings were `opened`. */
export const saveMediaSettings = (opened: MediaSettings, now: MediaSettings) =>
  request<MediaSettings>('/settings', {
    body: JSON.stringify(changedSettings(opened, now)),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })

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

interface UploadOptions {
  /** Told how much has been sent, from 0 to 1. */
  onProgress?: (sent: number) => void
  signal?: AbortSignal
}

/** `fetch` cannot tell how much of a file it has sent. */
const send = (body: FormData, { onProgress, signal }: UploadOptions) =>
  new Promise<MediaItem>((resolve, reject) => {
    const upload = new XMLHttpRequest()
    const fail = () => reject(new MediaError(upload.status))
    upload.open('POST', '/api/media')
    upload.responseType = 'json'
    upload.upload.addEventListener('progress', ({ loaded, total }) =>
      onProgress?.(total ? loaded / total : 0),
    )
    upload.addEventListener('load', () =>
      upload.status === 200 ? resolve(upload.response as MediaItem) : fail(),
    )
    upload.addEventListener('abort', fail)
    upload.addEventListener('error', fail)
    signal?.addEventListener('abort', () => upload.abort())
    upload.send(body)
  })

export function uploadMedia(file: File, options: UploadOptions = {}) {
  const body = new FormData()
  body.set('file', file)
  return whileUploading(
    // The demo answers `fetch` in the browser.
    DEMO_MODE
      ? request<MediaItem>('', { body, method: 'POST' })
      : send(body, options),
  )
}

const UNITS = ['KB', 'MB', 'GB', 'TB']

export function fileSize(bytes: number) {
  let size = Math.max(1, bytes / 1024)
  let unit = 0
  while (size >= 1024 && unit < UNITS.length - 1) {
    size /= 1024
    unit += 1
  }
  return `${unit ? size.toFixed(1) : Math.round(size)}${UNITS[unit]}`
}

/** Files that the server takes, by the extension people know them by. */
const FORMATS = {
  image: ['JPG', 'PNG', 'GIF', 'WEBP'],
  document: ['PDF', 'HWP', 'HWPX', 'DOCX', 'XLSX', 'PPTX'],
}

export const formatNames = (kind: MediaKind) => FORMATS[kind].join('·')

/** Refused formats of Office, and what to save them as instead. */
export const OLD_FORMATS: Record<string, string> = {
  DOC: 'DOCX',
  PPT: 'PPTX',
  XLS: 'XLSX',
}

/**
 * For the file dialog. The old formats can be chosen, to hear what to do: a
 * dialog that grays them out gives no reason.
 */
export const ACCEPTED = [
  ...FORMATS.image,
  'JPEG',
  ...FORMATS.document,
  ...Object.keys(OLD_FORMATS),
]
  .map((name) => `.${name.toLowerCase()}`)
  .join(',')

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

/** The format that the name of a file promises. */
export function formatOfFile({ name }: Pick<File, 'name'>) {
  const extension = name.split('.').at(-1)?.toUpperCase() ?? ''
  return extension === 'JPEG' ? 'JPG' : extension
}

/** Images or documents, or nothing if the format is refused. */
export const kindOfFormat = (format: string) =>
  (['image', 'document'] as const).find((kind) =>
    FORMATS[kind].includes(format),
  )
