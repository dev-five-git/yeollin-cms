import { queryOptions } from '@tanstack/react-query'

import { type Locale, readLocale } from './locale'

/** Last edit of one part of an entry, as the content API answers it. */
export interface ContentEdit {
  editedAt: string | null
  editedBy: string | null
  revision: number
}

export interface ContentConflict {
  edit: ContentEdit
  /** Every language shares all but `content`. `options` are those of a plugin. */
  part: 'content' | 'media' | 'options' | 'slug'
}

export interface ContentDeletion {
  deletedAt: string
  deletedBy: string
  /** It is still in the trash. */
  restorable?: boolean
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

/** What a language calls itself, as on its tab: 한국어, English, Français. */
export function nativeName(code: string) {
  const [first = '', ...rest] =
    new Intl.DisplayNames(code, { type: 'language' }).of(code) ?? code
  return first.toLocaleUpperCase(code) + rest.join('')
}

export function languageName(code: string, locale: Locale) {
  return new Intl.DisplayNames(locale, { type: 'language' }).of(code) ?? code
}

const GONE_ACCOUNT = { en: 'Deleted account', ko: '지운 계정' }

/** Stands for an account whose username the server has forgotten, which is empty then. */
export const goneAccount = (locale: Locale) => GONE_ACCOUNT[locale]

/** What people call an account: its name, or the username without one. */
export async function accountName(username: string) {
  if (!username) return goneAccount(readLocale())
  try {
    const response = await fetch(
      `/api/auth/names/${encodeURIComponent(username)}`,
    )
    const body = (await response.json()) as { name?: string | null }
    return (response.ok && body.name) || username
  } catch {
    return username
  }
}

/** Puts names in place of the usernames that the server knows people by. */
export const withNames = <Part extends string>(
  conflicts: { edit: ContentEdit; part: Part }[],
) =>
  Promise.all(
    conflicts.map(async ({ edit, part }) => ({
      edit: {
        ...edit,
        editedBy:
          edit.editedBy === null ? null : await accountName(edit.editedBy),
      },
      part,
    })),
  )

export const accountNameQuery = (username: string) =>
  queryOptions({
    queryFn: () => accountName(username),
    queryKey: ['account-name', username, username ? null : readLocale()],
    staleTime: 60_000,
  })
