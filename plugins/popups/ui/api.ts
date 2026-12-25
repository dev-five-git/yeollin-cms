import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { ShownItem } from '@/components/shown/shown'
import { contentKey } from '@/lib/content'
import type { RichText } from '@/lib/rich-text'

export const POPUPS_PATH = '/popups'

/** What a popup shows in one language. */
export interface PopupFields {
  alt: string
  body: RichText
  /** Reference in the media library. */
  image: string | null
  /** Whether it shows `body`, or `image` with its description and link. */
  kind: 'image' | 'text'
  link: string
  newWindow: boolean
}

export interface Popup extends ShownItem {
  fields: PopupFields
  title: string
}

/** How the site shows all of them. */
export interface Display {
  atOnce: number
  autoAdvance: boolean
  seconds: number
}

export interface PopupPage {
  display: Display
  page: number
  pageSize: number
  popups: Popup[]
  total: number
}

export const request = requestTo('/api/popups')

export const popupsKey = [...contentKey, 'popups']

/** A page of the list. The last one stays on screen until the next arrives. */
export const popupsQuery = ({
  page,
  pageSize,
  showing,
}: {
  page: number
  pageSize: number
  /** Empty for all of them. */
  showing: string
}) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<PopupPage>(
        `?${new URLSearchParams({
          page: String(page),
          pageSize: String(pageSize),
          ...(showing && { showing }),
        })}`,
      ),
    queryKey: [...popupsKey, 'list', showing, page, pageSize],
  })
