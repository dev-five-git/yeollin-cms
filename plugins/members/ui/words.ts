import type { BadgeProps } from '@/components/common/Badge'

import type { MemberKind, MemberRow, MemberStatus, Usernames } from './api'
import type { MembersText } from './members-text'

export const STATUS_TONES: Record<MemberStatus, BadgeProps['tone']> = {
  active: 'success',
  left: 'neutral',
  restricted: 'warning',
}

/** What new members are stays in the background. */
export const kindTone = (
  kinds: MemberKind[],
  id: string,
): BadgeProps['tone'] => (kinds[0]?.id === id ? 'neutral' : 'info')

/** As people write it, such as 010-1234-5678. Parts of it may be hidden already. */
export function phoneText(phone: string) {
  const found = phone.match(/^(02|\d{3})(\d{3,4})(\d{4})$/)
  // Those from abroad have rules of their own.
  return found && phone.startsWith('0') ? found.slice(1).join('-') : phone
}

/** The ways in which someone signs in, the first one first. */
export const loginsOf = (
  { logins, password }: Pick<MemberRow, 'logins' | 'password'>,
  usernames: Usernames,
  text: MembersText,
) => [
  ...(password ? [text.passwordOf[usernames]] : []),
  ...logins.map((service) => text.services[service]),
]

/** What stands below the name. Nothing where the email is the username. */
export const belowName = (
  { username }: MemberRow,
  usernames: Usernames,
  text: MembersText,
) => (usernames === 'email' ? '' : (username ?? text.onlyService))

/** Whole months from one day to another, both as 2026-10-14. Nothing if there are days left. */
export function monthsBetween(from: string, to: string) {
  const [first, last] = [from, to].map((day) => day.split('-').map(Number))
  const months = (last[0] - first[0]) * 12 + last[1] - first[1]
  // The 31st ends in the 30th, or in February.
  const lastOfMonth = new Date(Date.UTC(last[0], last[1], 0)).getUTCDate()
  return last[2] === Math.min(first[2], lastOfMonth) ? months : 0
}
