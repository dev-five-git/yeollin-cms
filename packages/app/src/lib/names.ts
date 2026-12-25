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

/** The names that are different. An empty one takes the name away. */
export function changedNames(before: Names, after: Names): Names | undefined {
  const changed = Object.entries(after)
    .map(([code, name]) => [code, name.trim()])
    .filter(([code, name]) => name !== (before[code] ?? ''))
  return changed.length > 0 ? Object.fromEntries(changed) : undefined
}
