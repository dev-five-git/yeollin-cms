import { isEmpty } from '@/lib/content-draft'
import { DEMO_USER, type DemoServer, json, languagesOf } from '@/lib/demo'
import type { DemoMail, DemoRequest } from '@/lib/plugin-parts'

import type { MailTemplate, MailTemplates, MailTranslation } from './api'
import { missingIn, openIn, unknownIn } from './values'

interface Text {
  body: string
  title: string
}

/** What someone has saved of a template. Until then it says what its plugin brings. */
interface Own extends Text {
  editedAt: string | null
  revision: number
  translations: Record<
    string,
    Text & {
      complete: boolean
      editedAt: string
      revision: number
      sourceRevision: number
    }
  >
}

const refuse = (code: string, status = 400, more = {}) =>
  json({ code, error: 'The demo refused the request.', ...more }, status)

/** Answers for `/api/mail` and what is below, as `plugins/mail/src/template.rs` does. */
export function demoTemplates(
  server: DemoServer,
  /** Whether mails can be sent. */
  status: () => Omit<MailTemplates, 'templates'>,
) {
  const owns: Record<string, Own> = {}

  /** Keys instead of the names that people write. */
  const keyed = (text: string, { values }: DemoMail) =>
    values.reduce(
      (all, { key, name }) =>
        [name.en, name.ko].reduce(
          (now, one) => now.replaceAll(`{{${one}}}`, `{{${key}}}`),
          all,
        ),
      text.replaceAll('&nbsp;', ' '),
    )
  const firstOf = (mail: DemoMail, locale: string): Text | undefined =>
    locale === 'en' || locale === 'ko' ? mail.first[locale] : undefined

  const translationOf = (mail: DemoMail, locale: string): MailTranslation => {
    const own = owns[mail.id]
    const mine = own?.translations[locale]
    const first = firstOf(mail, locale)
    const text = mine ?? first
    const complete = mine ? mine.complete : Boolean(first)
    const revision = own?.revision ?? 0
    const old = complete && (mine?.sourceRevision ?? 0) < revision
    return {
      complete,
      fields: { body: { html: text?.body ?? '' } },
      locale,
      revision: mine?.revision ?? 0,
      sourceRevision: revision,
      state: old
        ? 'outdated'
        : complete
          ? 'complete'
          : text && (text.title || !isEmpty({ html: text.body }))
            ? 'draft'
            : 'missing',
      textChangedAt: old ? (own?.editedAt ?? null) : null,
      title: text?.title ?? '',
      updatedAt: mine?.editedAt ?? null,
      updatedBy: mine ? DEMO_USER : null,
    }
  }

  const templateOf = (mail: DemoMail): MailTemplate => {
    const [owner, ...others] = languagesOf(server)
    const own = owns[mail.id]
    const text = own ?? firstOf(mail, owner)
    const { en, ko } = mail.first
    const first = ({ body, title }: Text) => ({ body: { html: body }, title })
    return {
      contentEdit: {
        editedAt: own?.editedAt ?? null,
        editedBy: own?.editedAt ? DEMO_USER : null,
        revision: own?.revision ?? 0,
      },
      fields: { body: { html: text?.body ?? '' } },
      firstWords: { en: first(en), ko: first(ko) },
      id: mail.id,
      inDefaultLanguage: mail.inDefaultLanguage ?? false,
      languages: [
        { locale: owner, state: text ? 'complete' : 'missing' },
        ...others.map((locale) => ({
          locale,
          state: translationOf(mail, locale).state,
        })),
      ],
      name: mail.name,
      note: mail.note,
      sourceRevision: own?.revision ?? 0,
      title: text?.title ?? '',
      values: mail.values,
    }
  }

  /** What was sent with keys, or why it cannot be saved. */
  const read = (
    mail: DemoMail,
    body: Record<string, unknown>,
    whole: boolean,
  ) => {
    const { fields, title = '' } = body as {
      fields?: { body?: { html?: string } }
      title?: string
    }
    const text = {
      body: keyed(fields?.body?.html ?? '', mail),
      title: keyed(title, mail),
    }
    if (
      unknownIn(text.title + text.body, mail.values).length > 0 ||
      openIn(text.title + text.body).length > 0
    ) {
      return refuse('UNKNOWN_VALUE')
    }
    if (whole) {
      if (isEmpty(text.title) || isEmpty({ html: text.body })) {
        return refuse('INCOMPLETE')
      }
      if (missingIn(text.body, mail.values).length > 0) {
        return refuse('VALUE_NEEDED')
      }
    }
    return text
  }
  const beginOwn = (mail: DemoMail): Own => {
    const [owner] = languagesOf(server)
    return (owns[mail.id] ??= {
      ...(firstOf(mail, owner) ?? { body: '', title: '' }),
      editedAt: null,
      revision: 0,
      translations: {},
    })
  }

  return {
    answer: ({ body, method, path }: DemoRequest): Response | null => {
      if (path === '/api/mail') {
        return json({
          ...status(),
          templates: server.mails().map(templateOf),
        })
      }
      const [, id, locale] =
        path.match(/^\/api\/mail\/([^/]+)(?:\/translations\/([^/]+))?$/) ?? []
      const mail = server.mails().find((one) => one.id === id)
      if (!mail) return null
      const now = new Date().toISOString()
      const before = owns[mail.id]
      const last = locale ? before?.translations[locale] : before
      const { base, revision } = body as {
        base?: { content?: number }
        revision?: number
      }
      const seen = locale ? revision : base?.content
      if (
        method === 'PUT' &&
        seen !== undefined &&
        seen < (last?.revision ?? 0)
      ) {
        const edit = {
          editedAt: last?.editedAt ?? now,
          editedBy: DEMO_USER,
          revision: last?.revision ?? 0,
        }
        return refuse('EDIT_CONFLICT', 409, {
          conflicts: [{ edit, part: 'content' }],
        })
      }
      if (method === 'PUT' && locale) {
        const complete = body.complete === true
        const text = read(mail, body, complete)
        if (text instanceof Response) return text
        const own = beginOwn(mail)
        own.translations[locale] = {
          ...text,
          complete,
          editedAt: now,
          revision: (own.translations[locale]?.revision ?? 0) + 1,
          sourceRevision: own.revision,
        }
      } else if (method === 'PUT') {
        const text = read(mail, body, true)
        if (text instanceof Response) return text
        const own = beginOwn(mail)
        if (text.title !== own.title || text.body !== own.body) {
          Object.assign(own, text, {
            editedAt: now,
            revision: own.revision + 1,
          })
        }
      }
      return json(locale ? translationOf(mail, locale) : templateOf(mail))
    },
    /** The words of the new default language take the place of the old ones. */
    changeDefaultLanguage: (from: string, to: string) => {
      for (const own of Object.values(owns)) {
        const next = own.translations[to]
        const { body, revision, title } = own
        own.translations[from] = {
          body,
          complete: true,
          editedAt: own.editedAt ?? new Date().toISOString(),
          revision: 1,
          sourceRevision: revision,
          title,
        }
        if (next) Object.assign(own, { body: next.body, title: next.title })
        delete own.translations[to]
      }
    },
  }
}
