import { json } from '@/lib/demo'
import { isEmail } from '@/lib/email'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { MailServer, MailValues, TestResult } from './api'
import { demoHistory } from './demo-history'
import { demoTemplates } from './demo-templates'

type Changes = Partial<MailValues & { password: string }>

const refuse = (code: string, status = 400) =>
  json({ code, error: 'The demo refused the request.' }, status)

export const demo: PluginDemo = (demoServer) => {
  let server: MailServer = {
    adminUrl: 'https://admin.example.com',
    fromAddress: 'no-reply@example.com',
    fromName: '한빛문화재단',
    hasPassword: true,
    host: 'smtp.example.com',
    isSetUp: true,
    port: 587,
    replyTo: 'info@example.com',
    security: 'startTls',
    username: 'no-reply@example.com',
  }

  const status = () => ({
    isSetUp: server.isSetUp,
    needsPassword: server.username !== '' && !server.hasPassword,
  })
  const templates = demoTemplates(demoServer, status)
  const history = demoHistory(demoServer, status)

  /** The settings after a change, or nothing if they still need the password. */
  const changed = ({ password, ...changes }: Changes): MailServer | null => {
    const next = { ...server, ...changes, isSetUp: true }
    const same = next.host === server.host && next.username === server.username
    const hasPassword =
      next.username !== '' && Boolean(password || (same && server.hasPassword))
    return next.username && !hasPassword ? null : { ...next, hasPassword }
  }

  return {
    answer: (request) => {
      const { body, method, path } = request
      if (path === '/api/mail-state') {
        const { isSetUp, needsPassword } = status()
        return json({
          state: needsPassword
            ? 'needsPassword'
            : isSetUp
              ? 'ready'
              : 'notSetUp',
        })
      }
      if (path === '/api/mail/settings') {
        if (method === 'PATCH') {
          const next = changed(body)
          if (!next) return refuse('PASSWORD_REQUIRED')
          server = next
        }
        return json(server)
      }
      if (path === '/api/mail/test' && method === 'POST') {
        const { settings = {}, to } = body as { settings?: Changes; to: string }
        if (!isEmail(to)) return refuse('INVALID_ADDRESS')
        const next = changed(settings)
        if (!next) return refuse('PASSWORD_REQUIRED')
        // Nothing is sent from the demo. This is how a wrong password looks.
        const wrong = settings.password === 'wrong'
        const result: TestResult = {
          reason: wrong ? 'login' : null,
          reply: wrong ? '535 Authentication failed' : null,
          sent: !wrong,
        }
        return json(result)
      }
      return history.answer(request) ?? templates.answer(request)
    },
    changeDefaultLanguage: templates.changeDefaultLanguage,
    records: [
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 20,
        kind: 'change',
        name: 'mail.settings_changed',
        payload: {
          changes: [
            { after: 'tls', before: 'startTls', key: 'security' },
            { after: 465, before: 587, key: 'port' },
            { after: null, before: null, key: 'password' },
          ],
        },
      },
      {
        action: 'sent',
        actor: 'admin',
        hours: 21,
        kind: 'change',
        name: 'mail.tested',
        payload: {
          reason: 'login',
          recipient: 'ha***@example.com',
          title: null,
        },
      },
    ],
    widgets: [
      {
        data: () => ({
          note: { en: 'Last 7 days', ko: '최근 7일' },
          value: history.failed(7),
        }),
        id: 'mail.failed-mails',
        path: '/mail/history?status=failed&days=7',
        title: { en: 'Mails not sent', ko: '보내지 못한 메일' },
        unit: { en: 'mails', ko: '건' },
      },
    ],
  }
}
