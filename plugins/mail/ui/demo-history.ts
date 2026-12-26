import { DAY, type DemoServer, json } from '@/lib/demo'
import type { DemoMail, DemoRequest } from '@/lib/plugin-parts'

import type { MailHistory, MailTemplates, SentMail } from './api'

/** With the whole address, which the server only shows in part. */
interface Sent extends Omit<SentMail, 'template'> {
  /** Of the plugin whose mail it is. */
  again?: () => void
  /** When someone has sent it again. */
  resentAt?: number
  templateId: string
}

const MINUTE = 60_000
/** How long it takes until a mail that someone sends again has arrived. */
const ON_ITS_WAY = 6_000
/** For how many days the server keeps the text of a mail that failed. */
const KEPT = 7

const masked = (address: string) => {
  const [name, domain] = address.split('@')
  return `${name.slice(0, 2)}***@${domain}`
}

/** What was sent for the first kind of mail, as a site has it after a while. */
function begin(mails: DemoMail[]): Sent[] {
  const [first] = mails
  if (!first) return []
  const ago = (time: number) => new Date(Date.now() - time).toISOString()
  const sent = (
    id: number,
    recipient: string,
    time: number,
    more: Partial<Sent> = {},
  ): Sent => ({
    attempts: 1,
    createdAt: ago(time),
    elsewhere: null,
    id: `mail-${id}`,
    notAgain: null,
    reason: null,
    recipient,
    status: 'sent',
    templateId: first.id,
    ...more,
  })
  return [
    sent(1, 'skylark@example.com', 8 * MINUTE),
    sent(2, 'minjun@example.com', 10 * MINUTE, {
      reason: 'noAnswer',
      status: 'sending',
    }),
    sent(3, 'do.yun@example.com', DAY + 25 * MINUTE, {
      attempts: 4,
      reason: 'noAnswer',
      status: 'failed',
    }),
    sent(4, 'yuna@example.com', DAY + 170 * MINUTE, {
      reason: 'unknownAddress',
      status: 'failed',
    }),
    sent(5, 'jihun@example.com', 2 * DAY, {
      reason: 'restored',
      status: 'failed',
    }),
    sent(6, 'harin@example.com', 9 * DAY, {
      attempts: 4,
      notAgain: 'tooLate',
      reason: 'mailboxFull',
      status: 'failed',
    }),
    sent(7, 'seoyeon@example.com', 9 * DAY + 18 * MINUTE),
    sent(8, 'do.yun@example.com', 14 * DAY),
    ...Array.from({ length: 18 }, (_, index) =>
      sent(
        9 + index,
        index % 2 ? 'info@example.com' : 'culture@example.com',
        (15 + index / 2) * DAY,
      ),
    ),
    sent(40, 'do.yun@example.com', 66 * DAY),
  ]
}

/** Those that belong to what other plugins have, such as an answer to someone. */
const ofPlugins = (mails: DemoMail[]): Sent[] =>
  mails.flatMap(({ againAt, id: templateId, sent }) =>
    (sent?.() ?? []).map(({ page, reason, ...mail }) => {
      const age = Date.now() - Date.parse(mail.createdAt)
      const gone = mail.status === 'failed' && age > KEPT * DAY
      const text =
        mail.status === 'replaced'
          ? againAt?.replaced
          : gone
            ? againAt?.possible
            : undefined
      return {
        ...mail,
        elsewhere: text ? { page, text } : null,
        notAgain: gone ? 'tooLate' : null,
        reason: reason as SentMail['reason'],
        templateId,
      }
    }),
  )

/** Answers for `/api/mail/messages`. */
export function demoHistory(
  server: DemoServer,
  status: () => Omit<MailTemplates, 'templates'>,
) {
  let mails: Sent[] | undefined
  const all = () => {
    mails ??= begin(server.mails())
    for (const mail of mails) {
      if (mail.resentAt && Date.now() - mail.resentAt > ON_ITS_WAY) {
        Object.assign(mail, { attempts: 1, reason: null, status: 'sent' })
        delete mail.resentAt
      }
    }
    return [...mails, ...ofPlugins(server.mails())].sort((a, b) =>
      b.createdAt.localeCompare(a.createdAt),
    )
  }
  const shown = ({
    again: _,
    resentAt: _resentAt,
    templateId,
    ...mail
  }: Sent): SentMail => ({
    ...mail,
    recipient: masked(mail.recipient),
    template: server.mails().find(({ id }) => id === templateId)?.name ?? null,
  })
  const refuse = (code: string) =>
    json({ code, error: 'The demo refused the request.' }, 409)

  return {
    answer: ({ body, method, path }: DemoRequest): Response | null => {
      if (method !== 'POST') return null
      if (path === '/api/mail/messages/search') {
        const wanted = body as {
          days?: number
          page?: number
          pageSize?: number
          recipient?: string
          status?: string
        }
        const address = wanted.recipient?.trim().toLowerCase()
        const days = wanted.days ?? (address ? 90 : 30)
        const { page = 1, pageSize = 20 } = wanted
        const found = all().filter(
          (mail) =>
            Date.parse(mail.createdAt) > Date.now() - days * DAY &&
            (!wanted.status || mail.status === wanted.status) &&
            (!address || mail.recipient === address),
        )
        const answer: MailHistory = {
          ...status(),
          any: all().length > 0,
          mails: found.slice((page - 1) * pageSize, page * pageSize).map(shown),
          page,
          pageSize,
          total: found.length,
        }
        return json(answer)
      }
      const id = path.match(/^\/api\/mail\/messages\/([^/]+)\/send$/)?.[1]
      const mail = all().find((one) => one.id === id)
      if (!mail) return null
      if (mail.status !== 'failed') return refuse('NOT_FAILED')
      if (mail.notAgain) return refuse('GONE')
      mail.again?.()
      Object.assign(mail, {
        attempts: 0,
        reason: null,
        resentAt: Date.now(),
        status: 'sending',
      })
      return json(shown(mail))
    },
    /** For the widget, which counts what the list shows. */
    failed: (days: number) =>
      all().filter(
        (mail) =>
          mail.status === 'failed' &&
          Date.parse(mail.createdAt) > Date.now() - days * DAY,
      ).length,
  }
}
