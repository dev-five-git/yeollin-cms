import type { Locale } from './locale'

/** For how many months personal data can stay. The server knows the same ones. */
export const RETENTION_MONTHS = [1, 3, 6, 12, 36, 60]

const TEXT = {
  en: {
    months: (months: number) =>
      `${months} ${months === 1 ? 'month' : 'months'}`,
    never: 'Never deleted automatically',
    years: (years: number) => `${years} ${years === 1 ? 'year' : 'years'}`,
  },
  ko: {
    months: (months: number) => `${months}개월`,
    never: '자동으로 파기하지 않음',
    years: (years: number) => `${years}년`,
  },
}

/** Such as 6개월 or 3년. Without any months the data stays until someone erases it. */
export function retentionName(months: number | null, locale: Locale) {
  const text = TEXT[locale]
  if (months === null) return text.never
  return months % 12 ? text.months(months) : text.years(months / 12)
}
