import { timeAt } from '@/lib/days'

/** A moment as the clocks of the site show it, such as 2026-12-20 09:00. */
export const localTime = (value: string, timeZone: string) =>
  // What someone has just chosen is in the time of the site already.
  /(Z|[+-]\d\d:\d\d)$/.test(value)
    ? timeAt(value, timeZone)
    : value.replace('T', ' ')
