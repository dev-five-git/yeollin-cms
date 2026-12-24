import type { Board } from './api'
import type { Post, PostStatus } from './posts-api'
import type { PostsText } from './posts-text'
import { localTime } from './site-time'

type Known = Pick<Post, 'publishedAt'> & { status: PostStatus }

const count = (posts: Known[], wanted: PostStatus) =>
  posts.filter(({ status }) => status === wanted).length

/** What visitors notice when posts are deleted. Empty if it is nothing. */
export function deletionEffect(
  posts: Known[],
  board: Board,
  { effects, plannedNote, shared }: PostsText,
  timeZone: string,
) {
  const seen = board.public ? count(posts, 'published') : 0
  const planned = count(posts, 'scheduled')
  if (posts.length === 1) {
    const [{ publishedAt }] = posts
    if (seen) return shared.deleteLiveOne
    return planned && publishedAt
      ? ` ${plannedNote(localTime(publishedAt, timeZone))}`
      : ''
  }
  return [
    seen ? shared.deleteLive(seen) : '',
    planned ? ` ${effects.deletePlanned(planned)}` : '',
  ].join('')
}

/** What visitors notice when posts are taken down, and what stays of them. */
export function unpublishEffect(
  posts: Known[],
  board: Board,
  { effects, unpublishNote }: PostsText,
) {
  const planned = count(posts, 'scheduled')
  const seen = board.public ? count(posts, 'published') : 0
  const others = posts.length - planned
  return [
    seen || !others ? unpublishNote : effects.unpublishHidden,
    planned ? effects.unpublishPlanned(planned) : '',
  ]
    .filter(Boolean)
    .join(' ')
}
