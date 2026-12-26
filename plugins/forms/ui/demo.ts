import { DEMO_NOW, json } from '@/lib/demo'
import type { DemoRecord, PluginDemo } from '@/lib/plugin-parts'

import type { FormPeriod } from './api'
import { demoDisposal } from './demo-disposal'
import { answerSubmissions, demoForms, demoSubmissions } from './demo-forms'
import { demoMails } from './demo-mails'

const NAME_IN_USE = {
  code: 'FORM_NAME_IN_USE',
  error: 'A form with this name already exists',
}

export const demo: PluginDemo = (server) => {
  const state = {
    forms: demoForms() as Array<Record<string, unknown>>,
    submissions: demoSubmissions(),
  }
  const disposal = demoDisposal(state)
  const whole = (form: Record<string, unknown>) => ({
    ...form,
    siteMonths: disposal.kind.months,
    submissionCount: state.submissions[String(form.id)]?.length ?? 0,
  })
  return {
    answer: ({ body, method, path, url }) => {
      const answer = answerSubmissions(state, path, method, url, () => body)
      if (answer) return json(answer.body, answer.status)
      if (path.startsWith('/api/forms/files/')) {
        return new Response('A file of the demo')
      }
      if (path === '/api/forms' && method === 'GET') {
        return json({
          forms: state.forms.map(whole),
          siteMonths: disposal.kind.months,
        })
      }
      const asked = path.match(/^\/api\/forms\/([^/]+)\/outlook$/)?.[1]
      if (asked) {
        const months = url.searchParams.get('months')
        return json({
          ...disposal.foresee(asked, {
            months: months === null ? null : Number(months),
            ofSite: url.searchParams.get('ofSite') === 'true',
          }),
          siteMonths: disposal.kind.months,
        })
      }
      const id = path.match(/^\/api\/forms\/([^/]+)$/)?.[1]
      const form = state.forms.find((entry) => entry.id === id)
      const taken = (name: unknown) =>
        state.forms.some((entry) => entry !== form && entry.name === name)
      if (path === '/api/forms' && method === 'POST') {
        if (taken(body.name)) return json(NAME_IN_USE, 409)
        const created = {
          ...body,
          createdAt: DEMO_NOW,
          createdBy: 'demo-admin',
          edits: {},
          id: `form-${server.next()}`,
          updatedAt: DEMO_NOW,
        }
        state.forms.unshift(created)
        return json(whole(created), 201)
      }
      if (!id || id === 'settings') return null
      if (!form) return json({ error: 'Form not found.' }, 404)
      if (method === 'PUT') {
        const { base: _base, ...changes } = body
        if (taken(changes.name)) return json(NAME_IN_USE, 409)
        Object.assign(form, changes, {
          // Languages that are left out keep their message.
          successMessageTranslations: {
            ...(form.successMessageTranslations as object),
            ...(changes.successMessageTranslations as object | undefined),
          },
          updatedAt: DEMO_NOW,
        })
        if (changes.period) disposal.schedule(id, changes.period as FormPeriod)
      }
      if (method === 'DELETE') {
        state.forms = state.forms.filter((item) => item !== form)
        delete state.submissions[id]
      }
      return json(whole(form))
    },
    disposalKinds: [disposal.kind],
    mails: demoMails,
    records: records(),
    widgets: [
      {
        data: () => ({
          note: { en: 'Received today', ko: '오늘 접수' },
          value: 7,
        }),
        id: 'forms.new-responses',
        path: '/forms/submissions?days=1',
        title: { en: 'New form responses', ko: '새 폼 응답' },
        unit: { en: 'responses', ko: '건' },
      },
      {
        id: 'forms.response-trend',
        note: {
          en: 'Responses that were deleted or erased do not count.',
          ko: '지우거나 파기한 응답은 세지 않습니다.',
        },
        subject: { en: 'Form responses', ko: '폼 응답' },
        title: { en: 'Form response trend', ko: '폼 응답 추이' },
        unit: { en: 'responses', ko: '건' },
      },
    ],
  }
}

function records(): DemoRecord[] {
  const formName = '행사 참가 신청'
  const people = ['admin', 'editor', 'seojun']
  const opened = (hours: number, actor: string, number: number) =>
    ({
      action: 'viewed',
      actor,
      hours,
      kind: 'personal',
      name: 'forms.submission-viewed',
      payload: { formName, number },
    }) satisfies DemoRecord
  return [
    {
      action: 'downloaded',
      actor: 'admin',
      hours: 0.4,
      kind: 'personal',
      name: 'forms.submissions-exported',
      payload: {
        count: 86,
        formName,
        from: '2026-09-27',
        numbers: '912-980, 998, 1003-1018',
        reason: 'work',
        reasonDetail: '11월 축제 참가자 명단 확인',
        searched: true,
        to: '2026-10-26',
      },
    },
    opened(0.6, 'admin', 1024),
    {
      action: 'downloaded',
      actor: 'editor',
      hours: 2,
      kind: 'personal',
      name: 'forms.file-downloaded',
      payload: { formName, number: 1024 },
    },
    {
      action: 'deleted',
      actor: 'seojun',
      hours: 24,
      kind: 'personal',
      name: 'forms.submission-deleted',
      payload: { formName, number: 998 },
    },
    ...Array.from({ length: 24 }, (_, index) =>
      opened(41 + index * 5, people[index % people.length], 1019 - index),
    ),
  ]
}
