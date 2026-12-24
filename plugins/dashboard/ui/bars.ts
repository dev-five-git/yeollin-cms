import type { DayCount } from './api'

export type Grouping = 'day' | 'month' | 'week'

export interface Bar {
  count: number
  /** How many days it covers. */
  days: number
  /** Short name for below the bar. */
  label: string
  /** Covers fewer days than the others, so its height says less. */
  partial: boolean
  /** Every day the bar covers, such as 9/27 ~ 10/3. */
  period: string
}

/** The bars of one part of a chart, for the same periods as those of the whole. */
export interface PartBars {
  bars: Bar[]
  id: string
  name: string
  total: number
}

/** 12/4 for 2026-12-04. */
const shortDate = (date: string) => {
  const [, month, day] = date.split('-').map(Number)
  return `${month}/${day}`
}

/** Bars that stay readable: at most 14 days, 14 weeks, or 37 months. */
export const groupingOf = (days: number): Grouping =>
  days <= 14 ? 'day' : days <= 98 ? 'week' : 'month'

/**
 * Weeks count back from the last day, so the recent ones are all complete and
 * comparable. What is left over becomes a shorter bar at the start.
 */
export function toBars(days: DayCount[]): Bar[] {
  const grouping = groupingOf(days.length)
  const groups = new Map<number | string, DayCount[]>()
  days.forEach((day, index) => {
    const key = {
      day: index,
      month: day.date.slice(0, 7),
      week: Math.floor((days.length - 1 - index) / 7),
    }[grouping]
    const group = groups.get(key)
    if (group) group.push(day)
    else groups.set(key, [day])
  })

  return [...groups.values()].map((group) => {
    const first = shortDate(group[0].date)
    const last = shortDate(group[group.length - 1].date)
    const [year, month] = group[0].date.split('-').map(Number)
    // Day 0 of the next month is the last day of this one.
    const full = {
      day: 1,
      month: new Date(Date.UTC(year, month, 0)).getUTCDate(),
      week: 7,
    }[grouping]
    const partial = group.length < full
    const range = first === last ? first : `${first} ~ ${last}`
    const isMonth = grouping === 'month'
    const label = isMonth ? group[0].date.slice(0, 7).replace('-', '.') : first
    return {
      count: group.reduce((sum, day) => sum + day.count, 0),
      days: group.length,
      label,
      partial,
      period: isMonth ? (partial ? `${label} (${range})` : label) : range,
    }
  })
}
