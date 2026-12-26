import type { BadgeProps } from '@/components/common/Badge'
import { timeAt } from '@/lib/days'

import type { ExportedInquiries, InquiryState, People } from './api'
import type { InquiriesText } from './inquiries-text'

export const STATE_TONES: Record<InquiryState, BadgeProps['tone']> = {
  done: 'success',
  received: 'info',
  working: 'warning',
}

/** What to call an administrator. */
export const personName = (
  username: string,
  people: People,
  text: InquiriesText,
) => (username ? (people[username] ?? username) : text.goneAccount)

/** The usernames with what to call them, which is more where two have the same name. */
export function personOptions(usernames: string[], people: People) {
  const names = usernames.map((username) => people[username])
  return usernames.map((username, index) => {
    const name = names[index]
    const shared = names.indexOf(name) !== names.lastIndexOf(name)
    return {
      label: name ? (shared ? `${name} (${username})` : name) : username,
      value: username,
    }
  })
}

/** What the Excel file has, with nothing hidden. */
export function fileOf(
  { inquiries, people }: ExportedInquiries,
  text: InquiriesText,
  timeZone: string,
) {
  const { columns } = text
  return {
    heads: [
      columns.number,
      columns.received,
      columns.state,
      columns.assignee,
      columns.name,
      columns.email,
      columns.title,
      columns.body,
      columns.files,
      columns.answers,
    ],
    rows: inquiries.map((own) => [
      own.number,
      timeAt(own.createdAt, timeZone),
      text.states[own.state],
      own.assignee === null ? '' : personName(own.assignee, people, text),
      own.name,
      own.email,
      own.title,
      own.body,
      own.files.join(', '),
      own.answers.join('\n\n'),
    ]),
  }
}
