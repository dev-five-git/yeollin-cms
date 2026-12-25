import { timeAt } from '@/lib/days'

import type { MemberFile } from './api'
import type { MembersText } from './members-text'
import { loginsOf, phoneText } from './words'

/** What the Excel file has, with the same columns as the list and nothing hidden. */
export function fileOf(
  { kinds, members, services, usernames }: MemberFile,
  {
    left,
    text,
    timeZone,
  }: {
    /** Of those who have left. */
    left: boolean
    text: MembersText
    timeZone: string
  },
) {
  const { columns } = text
  const day = (value: string | null) =>
    value ? timeAt(value, timeZone).slice(0, 10) : ''
  const all = [
    ...(usernames === 'chosen' ? [columns.username] : []),
    columns.name,
    columns.email,
    columns.phone,
    ...(services ? [columns.login] : []),
    ...(kinds.length > 1 ? [columns.kind] : []),
    columns.status,
    columns.joined,
    columns.signedIn,
    ...(left ? [columns.left, columns.eraseOn] : []),
  ]
  const rows = members.map((member) => [
    ...(usernames === 'chosen' ? [member.username ?? ''] : []),
    member.name ?? '',
    member.email ?? '',
    member.phone ? phoneText(member.phone) : '',
    ...(services ? [loginsOf(member, usernames, text).join(', ')] : []),
    ...(kinds.length > 1
      ? [kinds.find(({ id }) => id === member.kindId)?.name ?? '']
      : []),
    text.statuses[member.status],
    day(member.joinedAt),
    member.signedInAt ? timeAt(member.signedInAt, timeZone) : '',
    ...(left ? [day(member.leftAt), member.eraseOn ?? ''] : []),
  ])
  return { heads: all, rows }
}
