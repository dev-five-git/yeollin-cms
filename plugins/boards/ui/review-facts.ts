import { timeAt, todayAt } from '@/lib/days'

import type { Review } from './reviews-api'

const isPast = (moment: string) => Date.parse(moment) <= Date.now()

/** When the approved post appears that these are changes to, if nobody has seen it yet. */
export const waitsUntil = ({ scheduledAt }: Review) =>
  scheduledAt && !isPast(scheduledAt) ? scheduledAt : undefined

/**
 * What people should know before they approve it. The first one that is true:
 * - `over`: its last day is over, so nobody would see it.
 * - `late`: its planned time is over, so an approval publishes it at once.
 * - `sooner`: it does not wait for the time that was approved, but appears at once.
 */
export function factOf(review: Review, timeZone: string) {
  const { endsOn, kind, publishAt } = review
  if (endsOn && endsOn < todayAt(timeZone)) return 'over'
  const unseen = kind === 'new' || waitsUntil(review)
  if (unseen && publishAt && isPast(publishAt)) return 'late'
  return waitsUntil(review) && !publishAt ? 'sooner' : undefined
}

/** Without the year, unless it is another one. */
export function shortTime(value: string, timeZone: string) {
  const time = timeAt(value, timeZone)
  const year = todayAt(timeZone).slice(0, 5)
  return time.startsWith(year) ? time.slice(5) : time
}
