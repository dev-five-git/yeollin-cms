import type { BadgeProps } from '@/components/common/Badge'
import { daysBefore } from '@/lib/days'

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

/**
 * The day on which the server erases what stays for some months from this one on, both as
 * 2026-10-14. The first day does not count, and a month without such a day ends with its last.
 */
export function eraseDay(from: string, months: number) {
  const [year, month, day] = daysBefore(from, -1).split('-').map(Number)
  const end = new Date(Date.UTC(year, month - 1 + months, day))
  // What a shorter month does not have runs over into the next one.
  if (end.getUTCDate() !== day) end.setUTCDate(1)
  return end.toISOString().slice(0, 10)
}

/** For how many months something stays that goes on that day. Nothing if it is not by months. */
export function monthsKept(from: string, eraseOn: string) {
  const [first, last] = [from, daysBefore(eraseOn, 1)].map((day) =>
    day.split('-').map(Number),
  )
  const months = (last[0] - first[0]) * 12 + last[1] - first[1]
  return eraseDay(from, months) === eraseOn ? months : 0
}
