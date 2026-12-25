import { isEmail } from '@/lib/email'

import type { MailServer, MailValues, Security } from './api'

/** The port is text while someone types it. */
export interface MailDraft extends Omit<MailValues, 'port'> {
  password: string
  port: string
}

export type Problem =
  | 'ADDRESS_FORMAT'
  | 'ADDRESS_MISSING'
  | 'ADMIN_EXTRAS'
  | 'ADMIN_FORMAT'
  | 'ADMIN_MISSING'
  | 'HOST_MISSING'
  | 'PASSWORD_AGAIN'
  | 'PASSWORD_LOST'
  | 'PASSWORD_MISSING'
  | 'PORT'
  | 'REPLY_FORMAT'

/** Where the problem shows. */
export const FIELDS: Record<Problem, string> = {
  ADDRESS_FORMAT: 'mail-from-address',
  ADDRESS_MISSING: 'mail-from-address',
  ADMIN_EXTRAS: 'mail-admin-url',
  ADMIN_FORMAT: 'mail-admin-url',
  ADMIN_MISSING: 'mail-admin-url',
  HOST_MISSING: 'mail-host',
  PASSWORD_AGAIN: 'mail-password',
  PASSWORD_LOST: 'mail-password',
  PASSWORD_MISSING: 'mail-password',
  PORT: 'mail-port',
  REPLY_FORMAT: 'mail-reply-to',
}

/** Which port servers mostly use. */
export const PORTS: Record<Security, string> = {
  none: '25',
  startTls: '587',
  tls: '465',
}

export const valuesOf = ({
  hasPassword: _hasPassword,
  isSetUp: _isSetUp,
  ...values
}: MailServer): MailValues => values

/** The settings as the page starts with them. */
export const draftOf = (server: MailServer, here: string): MailDraft => ({
  ...valuesOf(server),
  // The server does not know under which address people open the admin.
  adminUrl: server.isSetUp ? server.adminUrl : here,
  password: '',
  port: String(server.port),
})

export function wantedOf({
  password,
  port,
  ...draft
}: MailDraft): Partial<MailValues & { password: string }> {
  return {
    adminUrl: draft.adminUrl.trim().replace(/\/+$/, ''),
    fromAddress: draft.fromAddress.trim(),
    fromName: draft.fromName.trim(),
    host: draft.host.trim(),
    port: Number(port),
    replyTo: draft.replyTo.trim(),
    security: draft.security,
    username: draft.username.trim(),
    // A password is of no use without an account.
    ...(password && draft.username.trim() && { password }),
  }
}

/** Whether nobody can read the password anymore, as the server has another key. */
export const isLost = ({ hasPassword, isSetUp, username }: MailServer) =>
  isSetUp && username !== '' && !hasPassword

/** What becomes of the password that is stored. */
export function passwordState(
  server: MailServer,
  { host, username }: MailDraft,
): 'again' | 'kept' | 'lost' | 'none' {
  if (!username.trim()) return 'none'
  if (isLost(server)) return 'lost'
  if (!server.hasPassword) return 'none'
  const same =
    host.trim() === server.host && username.trim() === server.username
  return same ? 'kept' : 'again'
}

/** What to say while there is no password but has to be one. */
export const MISSING: Record<'again' | 'lost' | 'none', Problem> = {
  again: 'PASSWORD_AGAIN',
  lost: 'PASSWORD_LOST',
  none: 'PASSWORD_MISSING',
}

function adminProblem(address: string): false | Problem {
  if (!address) return 'ADMIN_MISSING'
  let url: URL
  try {
    url = new URL(address)
  } catch {
    return 'ADMIN_FORMAT'
  }
  if (!/^https?:$/.test(url.protocol)) return 'ADMIN_FORMAT'
  return (
    Boolean(url.hash || url.search || url.username || url.password) &&
    'ADMIN_EXTRAS'
  )
}

/** Everything that is wrong at once, from top to bottom. The server checks it again. */
export function problemsOf(server: MailServer, draft: MailDraft): Problem[] {
  const [address, replyTo] = [draft.fromAddress.trim(), draft.replyTo.trim()]
  const port = draft.port.trim()
  const state = passwordState(server, draft)
  return [
    address ? !isEmail(address) && 'ADDRESS_FORMAT' : 'ADDRESS_MISSING',
    replyTo !== '' && !isEmail(replyTo) && 'REPLY_FORMAT',
    adminProblem(draft.adminUrl.trim()),
    !draft.host.trim() && 'HOST_MISSING',
    !(/^\d+$/.test(port) && Number(port) >= 1 && Number(port) <= 65_535) &&
      'PORT',
    draft.username.trim() !== '' &&
      !draft.password &&
      state !== 'kept' &&
      MISSING[state],
  ].filter((problem): problem is Problem => Boolean(problem))
}
