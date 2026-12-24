import { languageName, nativeName } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'

export interface SiteLanguage {
  code: string
  public: boolean
}

/** What the public API answers in a language that an entry is not finished in. */
export type MissingTranslation = 'defaultLanguage' | 'empty'

/** The languages as the page has them, in the order of the rows. */
export interface LanguageDraft {
  defaultLocale: string
  languages: SiteLanguage[]
  missingTranslation: MissingTranslation
}

/** Every language with a row, the default one among them. */
export const draftOf = ({
  defaultLocale,
  languages,
  missingTranslation,
}: LanguageDraft): LanguageDraft => ({
  defaultLocale,
  languages: languages.some(({ code }) => code === defaultLocale)
    ? languages
    : [{ code: defaultLocale, public: true }, ...languages],
  missingTranslation,
})

/** What to save. The default language needs no place of its own at the top. */
export const savedForm = (draft: LanguageDraft, opened: LanguageDraft) => ({
  ...draft,
  languages:
    draft.defaultLocale === opened.defaultLocale &&
    !opened.languages.some(({ code }) => code === opened.defaultLocale)
      ? draft.languages.filter(({ code }) => code !== draft.defaultLocale)
      : draft.languages,
})

/** Languages that can be added, by what they are called in Korea. */
const KNOWN =
  'ko en ja zh-Hans zh-Hant vi th id ms fil mn ru uz kk km lo my ne bn hi ur si ta ar fa he tr de fr es pt pt-BR it nl pl uk cs sk hu ro bg el sv da fi nb et lv lt sl hr sr sq ka hy az sw am'.split(
    ' ',
  )

/** The languages that have the words in one of their names, or in their code. */
export function findLanguages(words: string, taken: string[], locale: Locale) {
  const wanted = words.trim().toLowerCase()
  return KNOWN.filter((code) => !taken.includes(code))
    .map((code) => ({
      code,
      name: nativeName(code),
      translated: languageName(code, locale),
    }))
    .filter((language) =>
      [language.code, language.name, language.translated, optionOf(language)]
        .join('\n')
        .toLowerCase()
        .includes(wanted),
    )
}

/** As the list and the field show it, such as 简体中文 · zh-Hans. */
export const optionOf = ({ code, name }: { code: string; name: string }) =>
  `${name} · ${code}`
