'use client'

import { useQuery } from '@tanstack/react-query'

import { Alert, type AlertProps } from '@/components/common/Alert'
import type { ContentEntry } from '@/lib/content'
import { accountNameQuery } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'

import type { Board } from './api'
import type { PostsText } from './posts-text'
import { reviewText } from './review-text'
import { localTime } from './site-time'

/** What people should know about a request or its changes. Figma: 10:29162. */
export function ReviewNotice({
  board,
  entry: { own, publishedAt },
  locale,
  text,
  timeZone,
}: {
  board: Board
  entry: ContentEntry
  locale: Locale
  text: PostsText
  timeZone: string
}) {
  const { changed, review, state, values } = own ?? {}
  const who =
    review?.state === 'rejected' ? review.decidedBy : changed?.editedBy
  const person =
    useQuery({
      ...accountNameQuery(who ?? ''),
      enabled: typeof who === 'string',
    }).data ??
    who ??
    ''
  const words = reviewText(locale).notices
  const time = (value?: string | null) =>
    value ? localTime(value, timeZone) : ''
  const planned = state === 'scheduled'
  const shown = state === 'published' && board.public
  /** What visitors have until someone decides. */
  const still = shown
    ? words.stillShown
    : planned
      ? words.stillPlanned(time(publishedAt))
      : ''

  const notice = ((): AlertProps | undefined => {
    if (review?.state === 'requested') {
      return changed
        ? {
            description: [still, words.requestedChangesNote]
              .filter(Boolean)
              .join(' '),
            title: words.requestedChanges(time(review.requestedAt)),
            tone: 'info',
          }
        : {
            description: words.requestedNote,
            title: words.requested(time(review.requestedAt)),
            tone: 'info',
          }
    }
    if (review?.state === 'rejected') {
      const title = changed ? words.rejectedChanges : words.rejected
      return {
        description: [words.reason(review.reason ?? ''), changed && still]
          .filter(Boolean)
          .join(' '),
        title: title(person, time(review.decidedAt)),
        tone: 'error',
      }
    }
    if (changed && !board.approvalEnabled) {
      return {
        description: changed.editedBy
          ? words.applyingNote(person, time(changed.editedAt))
          : words.applyingNoteGone(time(changed.editedAt)),
        title: planned ? words.applyingPlanned : words.applying,
        tone: 'warning',
      }
    }
    if (state === 'ended') {
      return {
        description: board.approvalEnabled ? words.ended : text.endedNote,
        title: text.endedTitle(String(values?.endsOn)),
        tone: 'info',
      }
    }
    if (!changed) return undefined
    return planned
      ? {
          description: words.plannedNote,
          title: words.planned(time(publishedAt)),
          tone: 'info',
        }
      : {
          description: words.editedNote,
          title: shown ? words.edited : words.editedHidden,
          tone: 'info',
        }
  })()
  return notice && <Alert {...notice} />
}
