import { type DemoServer, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'
import { withChanges } from '@/lib/settings'
import type { Logo } from '@/lib/site'

import {
  type Background,
  BACKGROUNDS,
  type LanguagesProgress,
  type LogoFile,
  type SiteSettings,
} from './api'
import { mistakeOf, pngSize } from './logo-file'
import {
  codesOf,
  complete,
  lacksTexts,
  mistakesOf,
  registrationNumber,
  type TextName,
} from './site-info'

export const demo: PluginDemo = (server) => {
  const logos: Partial<Record<Background, Logo & LogoFile>> = {}
  const files = () => ({ dark: logos.dark ?? null, light: logos.light ?? null })

  const upload = async (background: Background, file: File | null) => {
    const size = file && (await pngSize(file))
    if (!size || (await mistakeOf(file))) {
      return json({ error: 'This file cannot be a logo.' }, 400)
    }
    logos[background] = {
      ...size,
      fileName: file.name,
      sizeBytes: file.size,
      url: URL.createObjectURL(file),
    }
    return json(files())
  }

  const stored = () => complete(server.settings.site as unknown as SiteSettings)

  return {
    answer: ({ body, file, method, path }) => {
      if (path === '/api/site/public' && method === 'GET') {
        const { dark, light } = files()
        const { contact: _, texts, ...site } = stored()
        const names = Object.entries(texts)
          .filter(
            ([code, { name }]) =>
              name &&
              (code === site.defaultLocale ||
                site.languages.some((own) => own.code === code && own.public)),
          )
          .map(([code, { name }]) => [code, name])
        return json({
          ...site,
          names: Object.fromEntries(names),
          logoDark: dark,
          logoLight: light,
        })
      }
      const site = stored()
      const codes = codesOf(site)
      if (path === '/api/site/languages') return json(codes)
      if (path === '/api/site/languages/progress') {
        return json(progress(codes, server))
      }
      if (path === '/api/site/settings' && method === 'PATCH') {
        const next = settled(site, body)
        if (!next) return json({ code: 'BAD_REQUEST' }, 400)
        if (next.defaultLocale !== site.defaultLocale) {
          const language = progress(codes, server).languages.find(
            ({ code }) => code === next.defaultLocale,
          )
          if (!language || language.incomplete + language.incompleteInTrash) {
            return json({ code: 'DEFAULT_LANGUAGE_INCOMPLETE' }, 409)
          }
          server.changeDefaultLanguage(site.defaultLocale, next.defaultLocale)
          for (const names of server.names()) {
            names[next.defaultLocale] ||=
              names[site.defaultLocale] ?? Object.values(names)[0] ?? ''
          }
        }
        server.settings.site = { ...next }
        return json(next)
      }
      if (path === '/api/site/logos') return json(files())
      const background = BACKGROUNDS.find(
        (name) => path === `/api/site/logos/${name}`,
      )
      if (!background) return null
      if (method === 'PUT') return upload(background, file)
      delete logos[background]
      return json(files())
    },
    settings: {
      adminName: '',
      contact: { email: 'info@example.com', phone: '02-1234-5678' },
      defaultLocale: 'ko',
      languages: [{ code: 'en', public: true }],
      missingTranslation: 'defaultLanguage',
      name: '열린 CMS',
      texts: {
        en: {
          name: 'Yeollin CMS',
          organization: 'Hanbit Cultural Foundation',
        },
        ko: {
          address: '서울특별시 종로구 한빛로 12',
          copyright: '© 한빛문화재단. All rights reserved.',
          name: '열린 CMS',
          note: '운영 시간 평일 09:00~18:00 (공휴일 휴관)',
          organization: '재단법인 한빛문화재단',
          searchDescription:
            '지역의 문화유산을 기록하고 전시·교육·연구로 누구나 문화를 누리도록 돕습니다.',
        },
      },
      timeZone: 'Asia/Seoul',
    },
  }
}

/** The settings after a change, or nothing if the server would refuse it. */
function settled(before: SiteSettings, body: Record<string, unknown>) {
  const next = complete(withChanges(before, body))
  const [old, now] = [before.defaultLocale, next.defaultLocale]
  const own = next.texts[now]
  if (next.name !== before.name) own.name = next.name
  if (now !== old) {
    for (const name of Object.keys(own) as TextName[]) {
      own[name] ||= next.texts[old][name]
    }
  }
  const { contact } = next
  contact.registrationNumber = registrationNumber(contact.registrationNumber)
  if (before.name && mistakesOf(own.name, contact).length > 0) return
  return { ...next, name: own.name }
}

/** Every entry of the demo in the trash is only in Korean. */
function progress(codes: string[], server: DemoServer): LanguagesProgress {
  const documents = server.documents()
  const inTrash = server.keepsDeleted()
    ? server.deleted.filter(({ kind }) => kind.startsWith('content.')).length
    : 0
  const known = documents.flatMap(({ languages }) =>
    languages.map(({ locale }) => locale),
  )
  const { defaultLocale, texts } = complete(
    server.settings.site as unknown as SiteSettings,
  )
  return {
    entriesInTrash: inTrash,
    lacking: codes.filter(
      (code) =>
        code !== defaultLocale &&
        (lacksTexts(texts, code, defaultLocale) ||
          server.names().some((names) => !names[code])),
    ),
    languages: [...new Set([...codes, ...known])].map((code) => {
      const states = documents.map(
        ({ collection, label, languages, status }) => ({
          collection,
          label,
          state:
            languages.find(({ locale }) => locale === code)?.state ?? 'missing',
          status,
        }),
      )
      type State = (typeof states)[number]
      const isFinished = ({ state }: State) =>
        state === 'complete' || state === 'outdated'
      const isIncomplete = ({ state }: State) => state !== 'complete'
      const finished = states.filter(isFinished)
      const kinds = Object.entries(
        Object.groupBy(states, ({ collection }) => collection),
      )
      return {
        code,
        collections: kinds.map(([name, own = []]) => ({
          complete: own.filter(isFinished).length,
          incomplete: own.filter(isIncomplete).length,
          label: own[0].label.en,
          labelKo: own[0].label.ko,
          name,
          total: own.length,
        })),
        incomplete: states.filter(isIncomplete).length,
        incompleteInTrash: code === 'ko' ? 0 : inTrash,
        published: finished.filter(({ status }) => status === 'published')
          .length,
        written: states.filter(({ state }) => state !== 'missing').length,
      }
    }),
  }
}
