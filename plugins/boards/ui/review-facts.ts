import { timeAt, todayAt } from '@/lib/days'

import type { Review } from './reviews-api'

/** Its last day is over, so nobody would see it. */
export const isOver = ({ endsOn }: Review, timeZone: string) =>
  Boolean(endsOn && endsOn < todayAt(timeZone))

/** Its planned time is over, so an approval publishes it at once. */
export const isLate = ({ kind, publishAt }: Review) =>
  kind === 'new' && Boolean(publishAt && Date.parse(publishAt) <= Date.now())

/** Without the year, unless it is another one. */
export function shortTime(value: string, timeZone: string) {
  const time = timeAt(value, timeZone)
  const year = todayAt(timeZone).slice(0, 5)
  return time.startsWith(year) ? time.slice(5) : time
}
