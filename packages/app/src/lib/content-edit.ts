import type { Locale } from './locale'

/** Last edit of one part of an entry, as the content API answers it. */
export interface ContentEdit {
  editedAt: string | null
  editedBy: string | null
  revision: number
}

export interface ContentConflict {
  edit: ContentEdit
  /** `shared` holds what every language uses: the slug and the image. */
  part: 'content' | 'shared'
}

export interface ContentDeletion {
  deletedAt: string
  deletedBy: string
}

/** Time of an edit, with the date unless it was today. */
export function editTime(value: string, timeZone: string, now = new Date()) {
  // Swedish writes dates as 2026-10-26 13:42.
  const format = new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeStyle: 'short',
    timeZone,
  })
  const [day, time] = format.format(new Date(value)).split(' ')
  return day === format.format(now).split(' ')[0] ? time : `${day} ${time}`
}

export function languageName(code: string, locale: Locale) {
  return new Intl.DisplayNames(locale, { type: 'language' }).of(code) ?? code
}
