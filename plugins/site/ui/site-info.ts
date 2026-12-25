import { isEmail } from '@/lib/email'

/** What the site says about itself in each language, in the order of the page. */
const TEXTS = [
  'name',
  'organization',
  'representative',
  'address',
  'copyright',
  'note',
  'searchTitle',
  'searchDescription',
] as const
const CONTACTS = ['phone', 'fax', 'email', 'registrationNumber'] as const

export type TextName = (typeof TEXTS)[number]
export type ContactName = (typeof CONTACTS)[number]
export type SiteTexts = Record<TextName, string>
/** The same in every language. */
export type SiteContact = Record<ContactName, string>

/** As many letters as the server takes. */
export const MOST_LETTERS: Record<ContactName | TextName, number> = {
  address: 200,
  copyright: 200,
  email: 254,
  fax: 50,
  name: 50,
  note: 1000,
  organization: 100,
  phone: 50,
  registrationNumber: 20,
  representative: 50,
  searchDescription: 300,
  searchTitle: 100,
}

/** Search engines cut off what is longer. */
export const SHOWN_LETTERS = { searchDescription: 160, searchTitle: 60 }

const REGISTRATION_DIGITS = 10

const blank = <Name extends string>(names: readonly Name[]) =>
  Object.fromEntries(names.map((name) => [name, ''])) as Record<Name, string>

export const BLANK_CONTACT = blank(CONTACTS)
export const BLANK_TEXTS = blank(TEXTS)

interface StoredInfo {
  contact?: Partial<SiteContact>
  defaultLocale: string
  languages: { code: string }[]
  texts?: Record<string, Partial<SiteTexts>>
}

/** Codes of the languages of the site, the default one first. */
export const codesOf = ({
  defaultLocale,
  languages,
}: Pick<StoredInfo, 'defaultLocale' | 'languages'>) => [
  ...new Set([defaultLocale, ...languages.map(({ code }) => code)]),
]

/** With every text of every language, as the server leaves out empty languages. */
export function complete<T extends StoredInfo>(site: T) {
  const { contact, texts = {} } = site
  const codes = new Set([...codesOf(site), ...Object.keys(texts)])
  return {
    ...site,
    contact: { ...BLANK_CONTACT, ...contact },
    texts: Object.fromEntries(
      [...codes].map((code): [string, SiteTexts] => [
        code,
        { ...BLANK_TEXTS, ...texts[code] },
      ]),
    ),
  }
}

/** What the public API answers with where a language has nothing of its own. */
export function standIns(
  texts: Record<string, SiteTexts>,
  locale: string,
  owner: string,
): SiteTexts {
  const own = texts[locale] ?? BLANK_TEXTS
  const source = texts[owner] ?? BLANK_TEXTS
  return {
    ...(locale === owner ? BLANK_TEXTS : source),
    searchTitle:
      (locale !== owner && source.searchTitle) ||
      own.name.trim() ||
      source.name,
  }
}

/** Whether a language would take over something of the default one in its place. */
export const lacksTexts = (
  texts: Record<string, SiteTexts>,
  locale: string,
  owner: string,
) =>
  TEXTS.some(
    (name) => texts[owner]?.[name] && !(texts[locale] ?? BLANK_TEXTS)[name],
  )

export type Mistake = 'email' | 'name' | 'registrationNumber'

/** What the server would refuse, in the order of the page. */
export function mistakesOf(name: string, contact: SiteContact): Mistake[] {
  const email = contact.email.trim()
  const digits = contact.registrationNumber.replace(/[\s-]/g, '')
  const wrong: Record<Mistake, boolean> = {
    email: email !== '' && !isEmail(email),
    name: !name.trim(),
    registrationNumber:
      digits !== '' &&
      !(digits.length === REGISTRATION_DIGITS && /^\d+$/.test(digits)),
  }
  return (['name', 'email', 'registrationNumber'] as const).filter(
    (one) => wrong[one],
  )
}

/** As the server writes it, such as 123-45-67890. */
export const registrationNumber = (text: string) =>
  text.replace(/[\s-]/g, '').replace(/^(\d{3})(\d{2})(\d{5})$/, '$1-$2-$3')
