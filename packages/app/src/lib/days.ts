/** The calendar date `count` days before this one, both as 2026-12-24. */
export const daysBefore = (date: string, count: number) =>
  new Date(Date.parse(date) - count * 86_400_000).toISOString().slice(0, 10)

/** Today at the site. */
export const todayAt = (timeZone: string) =>
  new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone }).format(
    new Date(),
  )
