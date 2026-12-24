import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import {
  type ContentEntry,
  contentKey,
  ContentRequestError,
  type ContentReview,
  isRecord,
  type LanguageState,
  type ListQuery,
  type OwnValues,
  parseEdit,
  parseEntry,
  requestError,
} from '@/lib/content'
import type { RichText } from '@/lib/rich-text'
import { saveFile } from '@/lib/save-file'

export const POSTS_API = '/api/boards/posts'
export const ATTACHMENTS_API = '/api/boards/attachments'

/** A file that visitors download from a post. */
export interface Attachment {
  id: string
  mimeType: string
  name: string
  sizeBytes: number
}

/** Those that the editor holds. */
export const attachmentsOf = ({ attachments }: OwnValues) =>
  (attachments ?? []) as Attachment[]

/** A link could not tell of a failure. */
export async function downloadAttachment({ id, name }: Attachment) {
  const response = await fetch(`${ATTACHMENTS_API}/${id}`)
  if (!response.ok) {
    throw await requestError(response, 'Could not download the file.')
  }
  saveFile(await response.blob(), name)
}

export type PostStatus =
  | 'draft'
  | 'ended'
  /** Someone else has to approve it before visitors see it. */
  | 'inReview'
  | 'published'
  | 'rejected'
  | 'scheduled'
  | 'unpublished'

/** Those that need a finished text, as visitors get to see it at some time. */
export const isPublished = (status: unknown) =>
  status === 'published' || status === 'scheduled' || status === 'ended'

/** Those that visitors see, or will, unless the board is private. */
export const isOnSite = (status: unknown) =>
  status === 'published' || status === 'scheduled'

/** What a post would become, or what visitors see. */
export interface PostVersion {
  attachments: Attachment[]
  categoryId: string | null
  endsOn: string | null
  pinned: boolean
  publishAt: string | null
  /** The default language first. */
  texts: {
    complete: boolean
    fields: { body: RichText; heroAlt?: string; heroImage: string | null }
    locale: string
    title: string
  }[]
}

export interface PostChanges {
  after: PostVersion
  before: PostVersion
}

export interface Post {
  author: string
  boardId: string
  /** Null if it has none. */
  categoryId: string | null
  createdAt: string
  /** The last change that visitors do not see yet. Lists have the post without it. */
  edit?: { editedAt: string; editedBy: string } | null
  /** Last day on the site, such as 2026-11-09. */
  endsOn: string | null
  /** Stays when the post is taken down. */
  firstPublishedAt: string | null
  id: string
  languages: { locale: string; state: LanguageState }[]
  /** How the site finds it. */
  number: number
  pinned: boolean
  publishedAt: string | null
  review?: ContentReview | null
  status: PostStatus
  title: string
}

export type PostQuery = ListQuery & { category: string }

interface PostPage {
  entries: Post[]
  total: number
}

/** A post as the editor of content knows entries. */
export function parsePost(value: unknown): ContentEntry | null {
  if (!isRecord(value)) return null
  const entry = parseEntry({
    ...value,
    collection: 'posts',
    slug: '',
    status: isPublished(value.status) ? 'published' : 'draft',
  })
  return (
    entry && {
      ...entry,
      own: {
        ...(isRecord(value.edit) && {
          changed: value.edit as unknown as {
            editedAt: string
            editedBy: string
          },
        }),
        ...(isRecord(value.review) && {
          review: value.review as unknown as ContentReview,
        }),
        edit: parseEdit(value.optionsEdit),
        state: String(value.status),
        values: {
          attachments: value.attachments ?? [],
          categoryId: String(value.categoryId ?? ''),
          endsOn: String(value.endsOn ?? ''),
          pinned: value.pinned === true,
          publishAt: String(value.publishAt ?? ''),
        },
      },
    }
  )
}

/** Which board a post is in, for links that only name the post. */
export const boardOfPostQuery = (id: string) =>
  queryOptions({
    queryFn: async () => {
      const response = await fetch(`${POSTS_API}/${id}`)
      if (!response.ok) {
        throw await requestError(response, 'Could not load the post.')
      }
      return ((await response.json()) as Post).boardId
    },
    queryKey: ['boards', 'post', id],
    retry: false,
  })

/** Both versions of a post that has changes nobody has approved. */
export async function loadChanges(id: string): Promise<PostChanges> {
  const response = await fetch(`${POSTS_API}/${id}/changes`)
  if (!response.ok) {
    throw await requestError(response, 'Could not load the changes.')
  }
  return response.json()
}

/** What the filter calls posts without a category. */
export const NO_CATEGORY = 'none'

/** Where the posts of a board are, for the menu and links. */
export const postsAddress = (slug: string) => `/boards?board=${slug}`

export async function loadPosts(
  board: string,
  list: PostQuery,
): Promise<PostPage> {
  const query = new URLSearchParams({
    board,
    order: list.order,
    page: String(list.page),
    pageSize: String(list.pageSize),
    sort: list.sort,
  })
  for (const name of ['search', 'category', 'status', 'incomplete'] as const) {
    if (list[name]) query.set(name, list[name])
  }
  const response = await fetch(`${POSTS_API}?${query}`)
  if (!response.ok) throw await requestError(response, 'Could not load posts.')
  return response.json()
}

/** A page of the posts of a board. The last one stays until the next arrives. */
export const postsQuery = (board: string, list: PostQuery) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => loadPosts(board, list),
    queryKey: [...contentKey, POSTS_API, board, list],
    retry: (failures, cause) =>
      !(cause instanceof ContentRequestError && cause.status < 500) &&
      failures < 2,
  })
