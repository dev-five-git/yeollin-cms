/** The calendar date `count` days before this one, both as 2026-12-24. */
export const daysBefore = (date: string, count: number) =>
  new Date(Date.parse(date) - count * 86_400_000).toISOString().slice(0, 10)

/**
 * The day on which the server erases what stays for some months from this one on, both as
 * 2026-10-14. The first day does not count, and a month without such a day ends with its last.
 */
export function eraseDay(from: string, months: number) {
  const [year, month, day] = daysBefore(from, -1).split('-').map(Number)
  const end = new Date(Date.UTC(year, month - 1 + months, day))
  // What a shorter month does not have runs over into the next one.
  if (end.getUTCDate() !== day) end.setUTCDate(1)
  return end.toISOString().slice(0, 10)
}

/** Date and time at the site, such as 2026-10-26 13:20. */
export const timeAt = (value: string, timeZone: string) =>
  new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeStyle: 'short',
    timeZone,
  }).format(new Date(value))

/** Date and time at the site to the second, such as 2026-10-26 13:20:41. */
export const momentAt = (value: string, timeZone: string) =>
  new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeStyle: 'medium',
    timeZone,
  }).format(new Date(value))

/** Today at the site. */
export const todayAt = (timeZone: string) =>
  new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone }).format(
    new Date(),
  )
