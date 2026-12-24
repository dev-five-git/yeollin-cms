import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { type ContentReview, requestError } from '@/lib/content'

import { loadChanges, type Post, POSTS_API } from './posts-api'

export const REVIEWS_API = '/api/boards/reviews'
export const APPROVALS_PATH = '/boards/approvals'
/** The most that the server lists, and decides about, at once. */
const MOST = 100

export type ReviewState = ContentReview['state']

/** A request for an approval, or one that was rejected. */
export interface Review {
  boardId: string
  /** Last day on the site after an approval. */
  endsOn: string | null
  /** Of the post. */
  id: string
  /** Changes to a post on the site, or one that nobody has seen. */
  kind: 'edit' | 'new'
  /** When an approval publishes it. Null for at once. */
  publishAt: string | null
  review: ContentReview
  /**
   * When the post appears as it was approved before. Null unless these are changes to one
   * that still waits for its time.
   */
  scheduledAt: string | null
  title: string
}

interface ReviewPage {
  /** By the ID of the board, in this state. */
  counts: Record<string, number>
  reviews: Review[]
  total: number
}

export interface Decision {
  decided: string[]
  gone: string[]
  own: string[]
  unfinished: string[]
}

/** A post as an approval would show it. */
export interface ReviewedPost extends Post {
  approval: { at: string; by: string } | null
  attachments: {
    id: string
    mimeType: string
    name: string
    sizeBytes: number
  }[]
  fields: { body: { html: string }; heroAlt?: string; heroImage: string | null }
}

async function read<T>(path: string, body?: object): Promise<T> {
  const response = await fetch(path, {
    ...(body && {
      body: JSON.stringify(body),
      headers: { 'Content-Type': 'application/json' },
      method: 'POST',
    }),
  })
  if (!response.ok) throw await requestError(response, 'Could not load it.')
  return response.json()
}

/** Everything about boards starts with the first part, so a change asks again. */
export const reviewsQuery = (state: ReviewState, board = '') =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({ pageSize: String(MOST), state })
      if (board) query.set('board', board)
      return read<ReviewPage>(`${REVIEWS_API}?${query}`)
    },
    queryKey: ['boards', 'reviews', state, board],
    // Others decide in the meantime.
    staleTime: 0,
  })

export const loadReviewed = (id: string) =>
  read<ReviewedPost>(`${POSTS_API}/${id}`)

/** What someone is about to approve. Another request may be about something else. */
export const reviewedQuery = ({ id, kind, review }: Review) =>
  queryOptions({
    queryFn: async () => {
      const [post, changes] = await Promise.all([
        loadReviewed(id),
        kind === 'edit' ? loadChanges(id).catch(() => null) : null,
      ])
      return { changes, post }
    },
    queryKey: ['boards', 'reviewed', id, kind, review.requestedAt],
    retry: false,
  })

/** Its text in one of the other languages. */
export const reviewedTextQuery = ({ id, review }: Review, language: string) =>
  queryOptions({
    queryFn: () =>
      read<Pick<ReviewedPost, 'fields' | 'title'>>(
        `${POSTS_API}/${id}/translations/${language}`,
      ),
    queryKey: ['boards', 'reviewed', id, review.requestedAt, language],
    retry: false,
  })

/** The server decides about nothing that has changed since the person saw it. */
export const decideReviews = (
  how: 'approve' | 'reject',
  reviews: Review[],
  reason?: string,
) =>
  read<Decision>(`${REVIEWS_API}/${how}`, {
    reason,
    reviews: reviews.map(({ id, review }) => ({
      id,
      requestedAt: review.requestedAt,
    })),
  })

/** Why nobody can decide about a request any more. */
export type Outcome =
  | { at: string; by: string; how: 'approved' | 'rejected' }
  | { how: 'cancelled' }

/** What has become of a request, or `again` if there is a new one. */
export async function outcomeOf(id: string): Promise<Outcome | 'again'> {
  const post = await loadReviewed(id).catch(() => null)
  if (post?.review?.state === 'requested') return 'again'
  if (post?.review) {
    const { decidedAt, decidedBy } = post.review
    return { at: decidedAt ?? '', by: decidedBy ?? '', how: 'rejected' }
  }
  return post?.approval
    ? { ...post.approval, how: 'approved' }
    : { how: 'cancelled' }
}

/** Asked again with every change of a board, as someone may ask once more. */
export const outcomeQuery = (id: string) =>
  queryOptions({
    queryFn: () => outcomeOf(id),
    queryKey: ['boards', 'outcome', id],
    staleTime: 0,
  })
