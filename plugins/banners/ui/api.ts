import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import {
  type ContentEntry,
  contentKey,
  isRecord,
  requestError,
} from '@/lib/content'
import type { ContentEdit } from '@/lib/content-edit'

export const BANNERS_PATH = '/banners'
export const SETTINGS_PATH = '/banners/settings'

/** Where the site shows banners. */
export interface Position {
  banners: number
  id: string
  /** Banners in the trash, which come back to this position. */
  inTrash: number
  name: string
  /** What sites ask for. It never changes. */
  slug: string
}

/** What a banner shows in one language. */
export interface BannerFields {
  alt: string
  /** Reference in the media library, for wide screens. */
  image: string | null
  link: string
  /** For phones. */
  mobileImage: string | null
  newWindow: boolean
}

export const SHOWINGS = ['planned', 'shown', 'ended'] as const
/** Where a banner is in its days. */
export type Showing = (typeof SHOWINGS)[number]

export interface Banner {
  contentEdit: ContentEdit
  /** Nothing if it stays. */
  endsOn: string | null
  fields: BannerFields
  id: string
  languages: ContentEntry['languages']
  name: string
  optionsEdit: ContentEdit
  positionId: string
  showing: Showing
  sourceRevision: number
  startsOn: string
  /** Set while it does not show, whatever its days are. */
  stopped: {
    at: string
    /** Username. */
    by: string
    /** It came back from the trash like this. */
    restored: boolean
  } | null
  updatedAt: string
  /** Username. */
  updatedBy: string
}

export interface BannerPage {
  banners: Banner[]
  page: number
  pageSize: number
  total: number
}

/** Sends a request, and fails with what the server says about it. */
export async function request<T>(
  path: string,
  method = 'GET',
  body?: object,
): Promise<T> {
  const response = await fetch(`/api/banners${path}`, {
    body: body && JSON.stringify(body),
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    method,
  })
  if (!response.ok) throw await requestError(response, 'Banners failed.')
  const answer: unknown = await response.json()
  if (!isRecord(answer)) throw new Error('The server returned invalid data.')
  return answer as T
}

/** Lists of banners and of positions, which count them. */
export const bannersKey = [...contentKey, 'banners']

export const positionsQuery = queryOptions({
  queryFn: async () =>
    (await request<{ positions: Position[] }>('/positions')).positions,
  queryKey: [...bannersKey, 'positions'],
  staleTime: 0,
})

/** A page of a position. The last one stays on screen until the next arrives. */
export const bannersQuery = (
  position: string,
  {
    page,
    pageSize,
    showing,
  }: {
    page: number
    pageSize: number
    /** Empty for all of them. */
    showing: string
  },
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<BannerPage>(
        `?${new URLSearchParams({
          page: String(page),
          pageSize: String(pageSize),
          position,
          ...(showing && { showing }),
        })}`,
      ),
    queryKey: [...bannersKey, 'list', position, showing, page, pageSize],
  })

/** Whether someone can show it again, as its last day is not over. */
export const canShowAgain = (
  { endsOn, stopped }: Pick<Banner, 'endsOn' | 'stopped'>,
  today: string,
) => Boolean(stopped) && (!endsOn || endsOn >= today)
