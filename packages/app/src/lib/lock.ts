import type { Locale } from './locale'

/** What the server answers once someone is locked out. */
export interface Lock {
  lockMinutes: number
  /** Wrong tries that lead to the lock. */
  maxAttempts: number
}

/** A time in words, in hours if it is that long. */
export function duration(minutes: number, locale: Locale): string {
  const [count, unit] =
    minutes % 60 === 0
      ? [minutes / 60, locale === 'en' ? 'hour' : '시간']
      : [minutes, locale === 'en' ? 'minute' : '분']
  if (locale === 'ko') return `${count}${unit}`
  return `${count} ${unit}${count === 1 ? '' : 's'}`
}
