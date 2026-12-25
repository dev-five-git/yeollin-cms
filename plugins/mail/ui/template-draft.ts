import { isEmpty } from '@/lib/content-draft'
import type { Locale } from '@/lib/locale'
import type { RichText } from '@/lib/rich-text'

import type { MailsText } from './mails-text'
import { type MailValue, missingIn, openIn, shownIn, unknownIn } from './values'

/** A template in one language as people write it, with the names of the values. */
export interface Draft {
  /** Always for the default language. */
  complete: boolean
  html: string
  title: string
}

/** What is wrong with each field, one line for each reason. */
export interface Errors {
  body?: string[]
  subject?: string[]
}

export const shownDraft = (
  {
    complete = true,
    fields,
    title,
  }: { complete?: boolean; fields: { body: RichText }; title: string },
  values: MailValue[],
  locale: Locale,
): Draft => ({
  complete,
  html: shownIn(fields.body.html, values, locale),
  title: shownIn(title, values, locale),
})

export const sameText = (a: Draft, b: Draft) =>
  a.title === b.title && a.html === b.html

/** Whether something is left to write. */
export const isBlank = ({ html, title }: Draft) =>
  isEmpty(title) || isEmpty({ html })

/** What the server would refuse. A text that nobody has finished may lack something. */
export function problemsOf(
  { html, title }: Draft,
  values: MailValue[],
  whole: boolean,
  locale: Locale,
  text: MailsText,
): Errors {
  const wrongIn = (words: string) => [
    ...openIn(words).map(text.open),
    ...unknownIn(words, values).map(text.unknown),
  ]
  const subject = wrongIn(title)
  const body = wrongIn(html)
  if (whole) {
    if (isEmpty(title)) subject.push(text.subjectMissing)
    if (isEmpty({ html })) body.push(text.bodyMissing)
    else {
      body.push(
        ...missingIn(html, values).map(({ name }) =>
          text.valueMissing(name[locale]),
        ),
      )
    }
  }
  return {
    ...(body.length > 0 && { body }),
    ...(subject.length > 0 && { subject }),
  }
}
