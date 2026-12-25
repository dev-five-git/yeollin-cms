/** What something is called, by language. */
export type Names = Record<string, string>

/** The name in the language of the admin, or in the one that everything has. */
export const nameOf = (names: Names, locale: string, owner: string) =>
  names[locale] ?? names[owner] ?? Object.values(names)[0] ?? ''

/** In the other languages, in one line. */
export const otherNames = (names: Names, languages: string[], own: string) =>
  languages
    .map((code) => names[code])
    .filter((name) => name && name !== own)
    .join(' · ')
