import {
  keepPreviousData,
  type QueryClient,
  queryOptions,
  useQueryClient,
} from '@tanstack/react-query'

import type { ContentEdit } from './content-edit'
import { type RequestNumber, throwIfMade } from './make-once'
import { OVERVIEW_KEY } from './overview'

export type LanguageState = 'complete' | 'draft' | 'missing' | 'outdated'

/** A request to someone else to approve an entry, or changes to it. */
export interface ContentReview {
  decidedAt: string | null
  /** Username. */
  decidedBy: string | null
  /** Why it was rejected. */
  reason: string | null
  requestedAt: string
  /** Username. */
  requestedBy: string
  state: 'rejected' | 'requested'
}

/** What only the plugin of the content knows about an entry, by name. */
export type OwnValues = Record<string, unknown>

export interface ContentEntry {
  id: string
  collection: string
  title: string
  slug: string
  status: 'draft' | 'published'
  author: string
  fields: Record<string, unknown>
  createdAt: string
  updatedAt: string
  publishedAt: string | null
  contentEdit: ContentEdit
  mediaEdit: ContentEdit
  slugEdit: ContentEdit
  updatedBy: string
  sourceRevision: number
  oldSlugs: { slug: string; usedUntil: string }[]
  firstPublishedAt: string | null
  firstPublishedBy: string | null
  languages: { locale: string; state: LanguageState }[]
  /** For content that a plugin has its own API for. */
  own?: {
    /** The last change that visitors do not see yet. The entry has it already. */
    changed?: { editedAt: string; editedBy: string }
    edit: ContentEdit
    review?: ContentReview
    /** How the plugin calls its status, if it has more of them. */
    state?: string
    values: OwnValues
  }
}

export interface ContentPage {
  entries: ContentEntry[]
  total: number
  page: number
  pageSize: number
}

export class ContentRequestError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly body: Record<string, unknown> = {},
  ) {
    super(message)
  }
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

export function parseEntry(value: unknown): ContentEntry | null {
  if (!isRecord(value) || !isRecord(value.fields)) return null
  if (
    typeof value.id !== 'string' ||
    typeof value.collection !== 'string' ||
    typeof value.title !== 'string' ||
    typeof value.slug !== 'string' ||
    (value.status !== 'draft' && value.status !== 'published') ||
    typeof value.author !== 'string' ||
    typeof value.createdAt !== 'string' ||
    typeof value.updatedAt !== 'string' ||
    (value.publishedAt !== null && typeof value.publishedAt !== 'string')
  ) {
    return null
  }
  return {
    id: value.id,
    collection: value.collection,
    title: value.title,
    slug: value.slug,
    status: value.status,
    author: value.author,
    fields: value.fields,
    createdAt: value.createdAt,
    updatedAt: value.updatedAt,
    publishedAt: value.publishedAt,
    contentEdit: parseEdit(value.contentEdit),
    mediaEdit: parseEdit(value.mediaEdit),
    slugEdit: parseEdit(value.slugEdit),
    updatedBy:
      typeof value.updatedBy === 'string' ? value.updatedBy : value.author,
    languages: Array.isArray(value.languages) ? value.languages : [],
    sourceRevision:
      typeof value.sourceRevision === 'number' ? value.sourceRevision : 0,
    oldSlugs: Array.isArray(value.oldSlugs) ? value.oldSlugs : [],
    firstPublishedAt:
      typeof value.firstPublishedAt === 'string'
        ? value.firstPublishedAt
        : null,
    firstPublishedBy:
      typeof value.firstPublishedBy === 'string'
        ? value.firstPublishedBy
        : null,
  }
}

export function parseEdit(value: unknown): ContentEdit {
  const edit = isRecord(value) ? value : {}
  return {
    editedAt: typeof edit.editedAt === 'string' ? edit.editedAt : null,
    editedBy: typeof edit.editedBy === 'string' ? edit.editedBy : null,
    revision: typeof edit.revision === 'number' ? edit.revision : 0,
  }
}

/** Every language shows the same image, so it is saved on its own. */

export function parsePage(value: unknown, requestedPage: number): ContentPage {
  if (!isRecord(value)) {
    throw new Error('The server returned invalid content data.')
  }
  const entries = Array.isArray(value.entries)
    ? value.entries.map(parseEntry).filter((entry) => entry !== null)
    : []
  return {
    entries,
    total: typeof value.total === 'number' ? value.total : 0,
    page: typeof value.page === 'number' ? value.page : requestedPage,
    pageSize: typeof value.pageSize === 'number' ? value.pageSize : 20,
  }
}

export async function requestError(
  response: Response,
  fallback: string,
): Promise<ContentRequestError> {
  const body = (await response.json().catch(() => null)) as unknown
  if (isRecord(body)) throwIfMade(body)
  const message =
    isRecord(body) && typeof body.error === 'string' ? body.error : fallback
  return new ContentRequestError(
    message,
    response.status,
    isRecord(body) ? body : {},
  )
}

/** Conditions of a list, as they stand in the address. */
export interface ListQuery {
  incomplete: string
  order: 'asc' | 'desc'
  page: number
  pageSize: number
  search: string
  sort: 'publishedAt' | 'title' | 'updatedAt'
  /** Empty for all of them. */
  status: string
}

export async function loadPage(
  apiPath: string,
  list: ListQuery,
): Promise<ContentPage> {
  const query = new URLSearchParams({
    order: list.order,
    page: String(list.page),
    pageSize: String(list.pageSize),
    sort: list.sort,
  })
  if (list.status) query.set('status', list.status)
  if (list.search) query.set('search', list.search)
  if (list.incomplete) query.set('incomplete', list.incomplete)
  const response = await fetch(`${apiPath}?${query}`)
  if (!response.ok) {
    throw await requestError(response, 'Could not load content.')
  }
  return parsePage(await response.json(), list.page)
}

async function mutate<T>(
  path: string,
  method: string,
  body?: unknown,
  number?: RequestNumber,
): Promise<T> {
  const response = await fetch(path, {
    body: body === undefined ? undefined : JSON.stringify(body),
    headers:
      body === undefined
        ? undefined
        : { 'Content-Type': 'application/json', ...number },
    method,
  })
  if (!response.ok) {
    throw await requestError(response, 'Could not save content.')
  }
  return (await response.json()) as T
}

/** Every list of entries starts with this key. */
export const contentKey = ['content']

/**
 * Forgets lists and widgets that are not on the screen, as they would show entries as
 * they were for up to a minute.
 */
export function forgetLists(client: QueryClient) {
  client.removeQueries({ queryKey: contentKey, type: 'inactive' })
  client.removeQueries({ queryKey: OVERVIEW_KEY, type: 'inactive' })
}

/** Sends a change of an entry. */
export function useMutate() {
  const client = useQueryClient()
  return async <T>(
    path: string,
    method: string,
    body?: unknown,
    number?: RequestNumber,
  ) => {
    try {
      return await mutate<T>(path, method, body, number)
    } finally {
      forgetLists(client)
    }
  }
}

/** A page of a list. The last one stays on screen until the next arrives. */
export const contentPageQuery = (apiPath: string, list: ListQuery) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => loadPage(apiPath, list),
    queryKey: [...contentKey, apiPath, list],
    retry: (failures, cause) =>
      !(cause instanceof ContentRequestError && cause.status < 500) &&
      failures < 2,
  })

/** An entry in one of the other languages. */
export interface ContentTranslation {
  complete: boolean
  fields: Record<string, unknown>
  /** Set while the image is newer than the translation. */
  mediaChangedAt: string | null
  revision: number
  sourceRevision: number
  state: LanguageState
  /** Set while the texts of the default language are newer. */
  textChangedAt: string | null
  title: string
  updatedAt: string | null
  updatedBy: string | null
}

async function load<T>(path: string): Promise<T> {
  const response = await fetch(path)
  if (!response.ok) {
    throw await requestError(response, 'Could not load content.')
  }
  return response.json()
}

export async function loadEntry(
  apiPath: string,
  id: string,
  parse = parseEntry,
) {
  const entry = parse(await load<unknown>(`${apiPath}/${id}`))
  if (!entry) throw new Error('The server returned invalid content data.')
  return entry
}

export const loadTranslation = (apiPath: string, id: string, locale: string) =>
  load<ContentTranslation>(`${apiPath}/${id}/translations/${locale}`)
