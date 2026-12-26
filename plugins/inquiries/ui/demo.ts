import type { Note } from '@/components/notes/NotesCard'
import { eraseDay, todayAt } from '@/lib/days'
import { DEMO_USER, json, languagesOf } from '@/lib/demo'
import type { DemoRequest, PluginDemo } from '@/lib/plugin-parts'

import type {
  AnswerResponse,
  ExportedInquiries,
  Handling,
  InquiryDetail,
  InquiryPage,
  InquiryReply,
  InquiryRow,
  InquiryState,
} from './api'
import { firstConsent } from './demo-consents'
import { demoDisposal } from './demo-disposal'
import { demoInquiries, type DemoInquiry } from './demo-inquiries'
import { demoMails, demoPost } from './demo-mails'
import { demoRecords } from './demo-records'
import type { FirstConsents } from './settings-api'

const ZONE = 'Asia/Seoul'
/** How long a mail is on its way. */
const MAIL_MS = 4_000
/** Of the site when the inquiries came in, which they keep. */
const MONTHS = 36
const UNIT = { en: 'inquiries', ko: '건' }

const refuse = (code: string, status = 400) =>
  json({ code, error: 'The demo refused the request.' }, status)
const now = () => new Date().toISOString()

const maskedName = (name: string) =>
  name.length < 3
    ? `${name[0]}*`
    : `${name[0]}${'*'.repeat(name.length - 2)}${name.at(-1)}`

const dayOf = (time: string) =>
  new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeZone: ZONE,
  }).format(new Date(time))

/** Text of an answer without its formatting. */
const plain = (html: string) => html.replace(/<[^>]+>/g, ' ').trim()

interface Conditions {
  assignee?: string
  from?: string
  memberId?: string
  search?: string
  state?: string
  to?: string
  unassigned?: boolean
}

export const demo: PluginDemo = (server) => {
  let inquiries = demoInquiries()
  for (const own of inquiries) {
    const last = own.answers.at(-1)
    if (own.state === 'done' && last) {
      own.eraseOn = eraseDay(dayOf(last.createdAt), MONTHS)
    }
  }
  const erase = (id: string) => {
    inquiries = inquiries.filter((one) => one.id !== id)
  }
  const disposal = demoDisposal(() => inquiries, erase, maskedName)

  const people = () =>
    Object.fromEntries(
      Object.entries(server.people()).filter(([, name]) => name),
    ) as Record<string, string>

  /** Someone of the plugin with the members, if there is one. */
  const memberOf = async (id: string) => {
    const response = await fetch(`/api/members/accounts/${id}`)
    if (!response.ok) return null
    const { member } = (await response.json()) as {
      member: Record<'email' | 'name' | 'username', null | string>
    }
    return {
      email: member.email,
      name: member.username ?? (member.name && maskedName(member.name)),
      page: `/members?id=${id}`,
    }
  }

  const find = async (conditions: Conditions = {}) => {
    const { assignee, from, search = '', state, to, unassigned } = conditions
    const { memberId } = conditions
    const email = memberId && (await memberOf(memberId))?.email
    const text = search.trim().toLowerCase()
    return inquiries.filter((own) => {
      const day = dayOf(own.createdAt)
      return (
        (!state || own.state === state) &&
        (!unassigned || own.assignee === null) &&
        (!assignee || own.assignee === assignee) &&
        (!memberId || own.email === email) &&
        (!from || day >= from) &&
        (!to || day <= to) &&
        [own.title, own.name, own.email].some((value) =>
          value.toLowerCase().includes(text),
        )
      )
    })
  }
  const rowOf = (own: DemoInquiry): InquiryRow => ({
    assignee: own.assignee,
    createdAt: own.createdAt,
    id: own.id,
    mailFailed: own.state !== 'done' && own.answers.at(-1)?.state === 'failed',
    name: maskedName(own.name),
    number: own.number,
    state: own.state,
    title: own.title,
  })

  const search = async ({ body }: DemoRequest) => {
    const {
      conditions,
      page = 1,
      pageSize = 20,
    } = body as { conditions?: Conditions; page?: number; pageSize?: number }
    const found = await find(conditions)
    const member = conditions?.memberId
      ? await memberOf(conditions.memberId)
      : null
    const answer: InquiryPage = {
      any: inquiries.length > 0,
      assignees: Object.keys(people()).sort(),
      inquiries: found.slice((page - 1) * pageSize, page * pageSize).map(rowOf),
      member: member && { name: member.name, page: member.page },
      page,
      pageSize,
      people: people(),
      total: found.length,
    }
    return json(answer)
  }

  const exported = async ({ body }: DemoRequest) => {
    const found = await find(body.conditions as Conditions)
    const answer: ExportedInquiries = {
      inquiries: found.map((own) => ({
        answers: own.answers.map((one) => plain(one.body)),
        assignee: own.assignee,
        body: own.body,
        createdAt: own.createdAt,
        email: own.email,
        files: own.files.map(({ name }) => name),
        name: own.name,
        number: own.number,
        state: own.state,
        title: own.title,
      })),
      people: people(),
    }
    return json(answer)
  }

  const move = (own: DemoInquiry, state: InquiryState) => {
    own.state = state
    own.eraseOn = state === 'done' ? eraseDay(todayAt(ZONE), MONTHS) : null
  }
  const handling = ({ assignee, eraseOn, state }: DemoInquiry): Handling => ({
    assignee,
    eraseOn,
    state,
  })
  /** As the plugin with the members has them, if there is one. */
  const whoIs = async (email: string) => {
    const response = await fetch('/api/members/accounts/search', {
      body: JSON.stringify({ conditions: { search: email } }),
      method: 'POST',
    })
    if (!response.ok) return { hasMembers: false, member: null }
    const { members } = (await response.json()) as {
      members: { id: string; name: null | string; username: null | string }[]
    }
    const [found] = members
    return {
      hasMembers: true,
      member: found
        ? {
            name: found.username ?? (found.name && maskedName(found.name)),
            page: `/members?id=${found.id}`,
          }
        : null,
    }
  }
  const detail = async (own: DemoInquiry): Promise<InquiryDetail> => ({
    ...handling(own),
    ...(await whoIs(own.email)),
    assignees: Object.keys(people()).sort(),
    body: own.body,
    createdAt: own.createdAt,
    draft: own.draft,
    draftRevision: own.draftRevision,
    email: own.email,
    files: own.files,
    id: own.id,
    name: own.name,
    notes: own.notes,
    number: own.number,
    people: people(),
    replies: own.answers,
    title: own.title,
  })

  const answered = (
    own: DemoInquiry,
    outcome: AnswerResponse['outcome'] = 'done',
  ) => {
    const { draft, draftRevision } = own
    const answer: AnswerResponse = {
      ...handling(own),
      draft,
      draftRevision,
      outcome,
      replies: own.answers,
    }
    return json(answer)
  }
  /** Every mail arrives in the demo. */
  const deliver = (own: DemoInquiry, reply: InquiryReply, asItWas = false) => {
    own.answers = asItWas
      ? own.answers.map((one) => (one.id === reply.id ? reply : one))
      : [...own.answers.filter(({ id }) => id !== reply.id), reply]
    if (!asItWas) {
      if (own.draft) own.draftRevision += 1
      own.draft = null
    }
    if (!own.draft && own.answers.at(-1)?.state !== 'failed') move(own, 'done')
    setTimeout(() => {
      own.answers = own.answers.map((one) =>
        one.id === reply.id ? { ...one, state: 'sent' } : one,
      )
    }, MAIL_MS)
  }
  const sendingAgain = (reply: InquiryReply): InquiryReply => ({
    ...reply,
    failure: null,
    state: 'sending',
  })
  const post = demoPost(
    () => inquiries,
    (own, id) => {
      const reply = own.answers.find((one) => one.id === id)
      if (reply) deliver(own, sendingAgain(reply), true)
    },
  )
  const mail = (...what: Parameters<typeof deliver>) => {
    const [own, reply] = what
    post.add(reply.id)
    deliver(...what)
    return answered(own)
  }
  const newReply = (body: unknown, id: string): InquiryReply => ({
    author: DEMO_USER,
    body: (body as { html: string }).html,
    createdAt: now(),
    failure: null,
    id,
    state: 'sending',
  })

  const answerAnswers = (
    { body, method }: DemoRequest,
    [id, action]: string[],
  ) => {
    const byReply = inquiries.find(({ answers }) =>
      answers.some((one) => one.id === id),
    )
    if (action === 'send') {
      const old = byReply?.answers.find((one) => one.id === id)
      if (!byReply || !old) return refuse('UNKNOWN_ANSWER', 404)
      if (body.body) return mail(byReply, newReply(body.body, id))
      return mail(byReply, sendingAgain(old), true)
    }
    const wanted = method === 'GET' ? id : body.inquiryId
    const own = inquiries.find((one) => one.id === wanted)
    if (!own) return refuse('UNKNOWN_INQUIRY', 404)
    if (method === 'GET') return answered(own)
    if (id !== 'draft') {
      return mail(own, newReply(body.body, `reply-${server.next()}`))
    }
    const { html } = body.body as { html: string }
    const empty = !plain(html)
    own.draft = empty
      ? null
      : {
          body: html,
          replyId: (body.replyId as string | undefined) ?? null,
          savedAt: now(),
          savedBy: DEMO_USER,
        }
    own.draftRevision += 1
    if (!empty) move(own, 'working')
    return answered(own)
  }

  const answerNotes = ({ body, method }: DemoRequest, id?: string) => {
    if (method === 'POST') {
      const own = inquiries.find((one) => one.id === body.inquiryId)
      if (!own) return refuse('UNKNOWN_INQUIRY', 404)
      const note: Note = {
        author: DEMO_USER,
        createdAt: now(),
        editedAt: null,
        id: 100 + server.next(),
        text: String(body.text).trim(),
      }
      own.notes = [...own.notes, note]
      return json(note)
    }
    const has = (note: Note) => String(note.id) === id
    const own = inquiries.find(({ notes }) => notes.some(has))
    const note = own?.notes.find(has)
    if (!own || !note) return refuse('UNKNOWN_NOTE', 404)
    if (method === 'DELETE') {
      own.notes = own.notes.filter((one) => one !== note)
      return json({ deletedId: note.id })
    }
    const edited = { ...note, editedAt: now(), text: String(body.text).trim() }
    own.notes = own.notes.map((one) => (one === note ? edited : one))
    return json(edited)
  }

  const answerInquiry = async (
    { body, method }: DemoRequest,
    [id, action]: string[],
  ) => {
    const own = inquiries.find(
      (one) => one.id === id || String(one.number) === id,
    )
    if (!own) return refuse('UNKNOWN_INQUIRY', 404)
    if (method === 'DELETE') {
      erase(own.id)
      return json({ deletedId: own.id })
    }
    if (action === 'state') {
      move(own, body.state as InquiryState)
      return json(handling(own))
    }
    if (action === 'assignee') {
      own.assignee = (body.assignee as null | string | undefined) ?? null
      if (own.assignee && own.state === 'received') move(own, 'working')
      return json(handling(own))
    }
    return json(await detail(own))
  }

  return {
    answer: (request) => {
      const { path } = request
      if (!path.startsWith('/api/inquiries/')) return
      const [part, ...rest] = path.split('/').slice(3)
      switch (part) {
        case 'answers':
          return answerAnswers(request, rest)
        case 'consents': {
          const { months } = disposal
          const answer: FirstConsents = {
            first: Object.fromEntries(
              languagesOf(server).map((code) => [
                code,
                firstConsent(code, months),
              ]),
            ),
            months,
          }
          return json(answer)
        }
        case 'export':
          return exported(request)
        case 'files':
          return new Response('This is a file of the demo.', {
            headers: { 'Content-Type': 'application/octet-stream' },
          })
        case 'notes':
          return answerNotes(request, rest[0])
        case 'search':
          return search(request)
        // The settings are the same for every plugin.
        case 'settings':
          return
      }
      return answerInquiry(request, [part, ...rest])
    },
    disposalKinds: [disposal],
    mails: demoMails(post.sent),
    records: demoRecords,
    settings: { consents: {}, notify: ['culture@example.com'] },
    widgets: [
      {
        data: () => {
          const waiting = inquiries.filter(({ state }) => state === 'received')
          const today = waiting.filter(
            ({ createdAt }) => dayOf(createdAt) === dayOf(now()),
          ).length
          return {
            note: { en: `${today} received today`, ko: `오늘 접수 ${today}건` },
            value: waiting.length,
          }
        },
        id: 'inquiries.waiting',
        path: '/inquiries?state=received',
        title: { en: 'Inquiries waiting', ko: '처리 대기 문의' },
        unit: UNIT,
      },
      {
        id: 'inquiries.inquiry-trend',
        note: {
          en: 'Inquiries that were deleted or erased do not count.',
          ko: '지우거나 파기한 문의는 세지 않습니다.',
        },
        subject: { en: 'Inquiries', ko: '문의' },
        title: { en: 'Inquiry trend', ko: '문의 추이' },
        unit: UNIT,
      },
    ],
  }
}
