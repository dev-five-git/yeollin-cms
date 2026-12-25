import { json } from '@/lib/demo'
import { isEmail } from '@/lib/email'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { MailServer, MailValues, TestResult } from './api'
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

  const templates = demoTemplates(demoServer, () => ({
    isSetUp: server.isSetUp,
    needsPassword: server.username !== '' && !server.hasPassword,
  }))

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
      return templates.answer(request)
    },
    changeDefaultLanguage: templates.changeDefaultLanguage,
  }
}
