import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { ShownItem } from '@/components/shown/shown'
import { contentKey } from '@/lib/content'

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

export interface Banner extends ShownItem {
  fields: BannerFields
  name: string
  positionId: string
}

export interface BannerPage {
  banners: Banner[]
  page: number
  pageSize: number
  total: number
}

export const request = requestTo('/api/banners')

/** Lists of banners and of positions, which count them. */
export const bannersKey = [...contentKey, 'banners']

export const positionsQuery = queryOptions({
  queryFn: async () =>
    (await request<{ positions: Position[] }>('/positions')).positions,
  queryKey: [...bannersKey, 'positions'],
  staleTime: 0,
})

/**
 * Positions with a banner that is not finished in the language. Only asked for when
 * someone arrives: finishing or deleting the last one must not change the tab.
 */
export const unfinishedQuery = (language: string) =>
  queryOptions({
    queryFn: async () =>
      (
        await request<{ positions: Position[] }>(
          `/positions?${new URLSearchParams({ incomplete: language })}`,
        )
      ).positions,
    gcTime: 0,
    queryKey: ['unfinished-banners', language],
    staleTime: Number.POSITIVE_INFINITY,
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
