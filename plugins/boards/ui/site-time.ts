/** A moment as the clocks of the site show it, such as 2026-12-20 09:00. */
export function localTime(value: string, timeZone: string) {
  // What someone has just chosen is in the time of the site already.
  if (!/(Z|[+-]\d\d:\d\d)$/.test(value)) return value.replace('T', ' ')
  return new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeStyle: 'short',
    timeZone,
  }).format(new Date(value))
}
