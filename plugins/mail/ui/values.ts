import type { Locale } from '@/lib/locale'

/** Something that is different in every mail, such as the name of a form. */
export interface MailValue {
  example: Record<Locale, string>
  key: string
  name: Record<Locale, string>
  /** Whether a mail is of no use without it. */
  needed: boolean
}

/** Between two pairs of braces, as the server reads it. */
const PLACE = /\{\{([^{}]*)\}\}/g

/** The editor keeps some spaces as those that do not break. */
const clean = (name: string) =>
  name
    .replace(/<[^>]*>/g, '')
    .replaceAll('&nbsp;', ' ')
    .replaceAll('\u00a0', ' ')
    .trim()

/** By its key or its name in any language, as people may paste what others wrote. */
const valueNamed = (name: string, values: MailValue[]) =>
  values.find((value) =>
    [value.key, value.name.en, value.name.ko].includes(name),
  )

const namesIn = (text: string) =>
  [...text.matchAll(PLACE)].map(([, name]) => clean(name))

export const inBraces = (name: string) => `{{${name}}}`

/** A text with the names that people read instead of the keys. */
export const shownIn = (text: string, values: MailValue[], locale: Locale) =>
  text.replace(PLACE, (place, name: string) => {
    const value = valueNamed(clean(name), values)
    return value ? inBraces(value.name[locale]) : place
  })

/** What people wrote between braces that is no value. */
export const unknownIn = (text: string, values: MailValue[]) => [
  ...new Set(namesIn(text).filter((name) => !valueNamed(name, values))),
]

/** Names that begin and do not end, as someone has deleted a brace. */
export const openIn = (text: string) => [
  ...new Set(
    [...text.replace(PLACE, '').matchAll(/\{\{([^{}<]*)/g)].map(([, name]) =>
      clean(name),
    ),
  ),
]

/** Values that a body cannot do without. */
export function missingIn(body: string, values: MailValue[]) {
  const used = namesIn(body).map((name) => valueNamed(name, values))
  return values.filter((value) => value.needed && !used.includes(value))
}
