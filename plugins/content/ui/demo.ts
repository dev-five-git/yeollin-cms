import { daysAgo, DEMO_USER, type DemoDeleted, json } from '@/lib/demo'
import type { DemoRecord, PluginDemo } from '@/lib/plugin-parts'

import {
  answerContent,
  answerOf,
  changeDefault,
  demoEntries,
  type DemoEntry,
  newEntry,
  written,
} from './demo-entries'

const KIND = 'content.pages'

/** The summary and the body without their formatting. */
const wordsOf = (fields: Record<string, unknown>) => {
  const { html = '' } = (fields.body ?? {}) as { html?: string }
  return `${fields.excerpt ?? ''} ${html}`
    .replace(/<\/?(?:strong|em|u|a)\b[^>]*>/g, '')
    .replace(/<[^>]*>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

export const demo: PluginDemo = (server) => {
  const entries = demoEntries()

  const discard = (
    entry: DemoEntry,
    deletedAt: string,
    deletedBy: string,
  ): DemoDeleted => ({
    deletedAt,
    deletedBy,
    id: entry.id,
    kind: KIND,
    name: entry.title,
    restore: (as) => {
      const inUse = (slug: string) =>
        entries.some(
          (other) =>
            other.slug === slug ||
            other.oldSlugs.some((old) => old.slug === slug),
        )
      const slug = as ?? entry.slug
      if (inUse(slug)) {
        let number = 2
        while (inUse(`${entry.slug}-${number}`)) number += 1
        return { slug, suggestion: `${entry.slug}-${number}` }
      }
      entries.unshift({
        ...entry,
        publishedAt: null,
        slug,
        status: 'draft',
        updatedAt: daysAgo(0),
        updatedBy: DEMO_USER,
      })
    },
  })
  const deleted = (
    id: string,
    title: string,
    slug: string,
    days: number,
    by: string,
  ) =>
    discard(
      newEntry(
        id,
        title,
        slug,
        written('', `<p>${title}</p>`),
        daysAgo(days + 60),
      ),
      daysAgo(days),
      by,
    )
  server.deleted.push(
    deleted('trash-careers', '채용 안내 (2025)', 'careers-2025', 1, 'admin'),
    deleted('trash-event', '이벤트 안내 (초안)', 'event', 16, 'seojun'),
    // Another page of the demo has this slug.
    deleted('trash-visit', '구 오시는 길', 'visit', 26, 'admin'),
  )

  const languages = () => {
    const { defaultLocale, languages: others = [] } = (server.settings.site ??
      {}) as { defaultLocale?: string; languages?: { code: string }[] }
    return [
      ...new Set([defaultLocale ?? 'ko', ...others.map(({ code }) => code)]),
    ]
  }

  return {
    answer: ({ body, method, path, url }) => {
      const named = path.split('/')[4]
      const entry = entries.find(({ id }) => id === named)
      const gone = server.deleted.find(({ id }) => id === named)
      if (path.startsWith('/api/content/') && gone && !entry) {
        const { deletedAt, deletedBy } = gone
        return json(
          {
            code: 'DELETED',
            deletedAt,
            deletedBy,
            restorable: server.keepsDeleted(),
          },
          410,
        )
      }
      const answer = answerContent(
        entries,
        path,
        method,
        body,
        url,
        () => `page-${server.next()}`,
        languages(),
      )
      if (entry && method === 'DELETE') {
        server.deleted.unshift(discard(entry, daysAgo(0), DEMO_USER))
      }
      return answer && json(answer.body, answer.status)
    },
    changeDefaultLanguage: (from, to) =>
      entries.forEach((entry) => changeDefault(entry, from, to)),
    documents: () =>
      entries.map((entry) => ({
        collection: entry.collection,
        id: entry.id,
        languages: answerOf(entry, [
          ...new Set([...languages(), ...Object.keys(entry.translations)]),
        ]).languages,
        source: JSON.stringify([entry.fields, entry.translations]),
        status: entry.status,
        texts: languages().flatMap((locale, index) => {
          const { fields, title } = index
            ? (entry.translations[locale] ?? {})
            : entry
          return fields
            ? [{ locale, text: wordsOf(fields), title: title ?? '' }]
            : []
        }),
        title: entry.title,
        updatedAt: entry.updatedAt,
      })),
    records: RECORDS,
    trashKinds: [{ name: KIND, title: { en: 'Pages', ko: '페이지' } }],
    widgets: [
      {
        data: () => ({
          note: null,
          value: entries.filter(({ status }) => status === 'draft').length,
        }),
        id: 'content.draft-pages',
        path: '/content/pages?status=draft',
        title: { en: 'Draft pages', ko: '초안 페이지' },
        unit: { en: 'pages', ko: '건' },
      },
    ],
  }
}

const RECORDS: DemoRecord[] = [
  {
    action: 'published',
    actor: 'editor',
    hours: 4,
    kind: 'change',
    name: 'content.published',
    payload: { content: { collection: 'pages', title: '기관 소개' } },
  },
  {
    action: 'deleted',
    actor: 'admin',
    hours: 23,
    kind: 'change',
    name: 'content.deleted',
    payload: { content: { collection: 'pages', title: '2025 행사 안내' } },
  },
  {
    action: 'edited',
    actor: 'editor',
    hours: 35,
    kind: 'change',
    name: 'content.translation_saved',
    payload: { collection: 'pages', locale: 'en', title: '기관 소개' },
  },
]
