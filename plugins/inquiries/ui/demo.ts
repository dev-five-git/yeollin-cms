import { json } from '@/lib/demo'
import type { DemoRequest, PluginDemo } from '@/lib/plugin-parts'

import type { InquiryFile, InquiryPage, InquiryRow } from './api'
import { demoInquiries, type DemoInquiry } from './demo-inquiries'

const ZONE = 'Asia/Seoul'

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
  search?: string
  state?: string
  to?: string
  unassigned?: boolean
}

export const demo: PluginDemo = (server) => {
  const inquiries = demoInquiries()

  const people = () =>
    Object.fromEntries(
      Object.entries(server.people()).filter(([, name]) => name),
    ) as Record<string, string>

  const find = (conditions: Conditions = {}) => {
    const { assignee, from, search = '', state, to, unassigned } = conditions
    const text = search.trim().toLowerCase()
    return inquiries.filter((own) => {
      const day = dayOf(own.createdAt)
      return (
        (!state || own.state === state) &&
        (!unassigned || own.assignee === null) &&
        (!assignee || own.assignee === assignee) &&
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

  const search = ({ body }: DemoRequest) => {
    const {
      conditions,
      page = 1,
      pageSize = 20,
    } = body as { conditions?: Conditions; page?: number; pageSize?: number }
    const found = find(conditions)
    const answer: InquiryPage = {
      any: inquiries.length > 0,
      assignees: Object.keys(people()).sort(),
      inquiries: found.slice((page - 1) * pageSize, page * pageSize).map(rowOf),
      page,
      pageSize,
      people: people(),
      total: found.length,
    }
    return json(answer)
  }

  const exported = ({ body }: DemoRequest) => {
    const answer: InquiryFile = {
      inquiries: find(body.conditions as Conditions).map((own) => ({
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

  return {
    answer: (request) => {
      switch (request.path) {
        case '/api/inquiries/search':
          return search(request)
        case '/api/inquiries/export':
          return exported(request)
      }
    },
    settings: { consents: {}, notify: ['culture@example.com'] },
  }
}
