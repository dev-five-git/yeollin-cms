import { queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import { keptWhileEditing } from '@/lib/settings'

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
