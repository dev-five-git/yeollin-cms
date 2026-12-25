import { queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { ContentEntry, LanguageState } from '@/lib/content'
import type { ContentEdit } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import type { RichText } from '@/lib/rich-text'
import { keptWhileEditing } from '@/lib/settings'

import type { MailValue } from './values'

export const MAIL_PATH = '/mail'
export const HISTORY_PATH = '/mail/history'
export const SETTINGS_PATH = '/mail/settings'

export type Security = 'none' | 'startTls' | 'tls'

/** What people can change of the settings, without the password. */
export interface MailValues {
  /** Links in mails lead there. */
  adminUrl: string
  fromAddress: string
  /** Empty for the name of the site. */
  fromName: string
  host: string
  port: number
  /** Empty for the address of the sender. */
  replyTo: string
  security: Security
  /** Empty to connect without an account. */
  username: string
}

export interface MailServer extends MailValues {
  /** Nobody can read the password itself. */
  hasPassword: boolean
  /** Whether someone has saved the settings. Mails fail until then. */
  isSetUp: boolean
}

/** Why a mail was not sent. */
export type Reason =
  | 'failed'
  | 'login'
  | 'mailboxFull'
  | 'noAnswer'
  | 'noPassword'
  | 'noSettings'
  | 'refused'
  | 'restored'
  | 'sender'
  | 'unknownAddress'
  | 'unknownHost'
  | 'unreachable'

export interface TestResult {
  reason: Reason | null
  /** What the server said about it. */
  reply: string | null
  sent: boolean
}

export const request = requestTo('/api/mail')

export const mailKey = ['mail']

export const mailServerQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<MailServer>('/settings'),
  queryKey: [...mailKey, 'settings'],
})

/** A kind of mail, with what it says in the default language. */
export interface MailTemplate {
  contentEdit: ContentEdit
  fields: { body: RichText }
  /** What it said before anyone changed it, by language. */
  firstWords: Partial<Record<string, { body: RichText; title: string }>>
  id: string
  /** The default language first. */
  languages: ContentEntry['languages']
  name: Record<Locale, string>
  /** Who gets it and when. */
  note: Record<Locale, string>
  sourceRevision: number
  /** The subject. */
  title: string
  values: MailValue[]
}

export interface MailTranslation {
  complete: boolean
  fields: { body: RichText }
  locale: string
  revision: number
  sourceRevision: number
  state: LanguageState
  /** Set while the default language is newer. */
  textChangedAt: string | null
  title: string
  updatedAt: string | null
  updatedBy: string | null
}

export interface MailTemplates {
  isSetUp: boolean
  /** Whether someone has to enter the password of the server again. */
  needsPassword: boolean
  templates: MailTemplate[]
}

export const templatesQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => request<MailTemplates>(''),
  queryKey: [...mailKey, 'templates'],
})
