import { type DemoServer, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'
import { withChanges } from '@/lib/settings'
import type { Logo } from '@/lib/site'

import {
  type Background,
  BACKGROUNDS,
  type LanguagesProgress,
  type LogoFile,
} from './api'
import type { LanguageDraft } from './language-draft'
import { mistakeOf, pngSize } from './logo-file'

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

  return {
    answer: ({ body, file, method, path }) => {
      if (path === '/api/site/public' && method === 'GET') {
        const { dark, light } = files()
        return json({
          ...server.settings.site,
          logoDark: dark,
          logoLight: light,
        })
      }
      const site = server.settings.site as unknown as LanguageDraft
      const codes = [
        ...new Set([
          site.defaultLocale,
          ...site.languages.map(({ code }) => code),
        ]),
      ]
      if (path === '/api/site/languages') return json(codes)
      if (path === '/api/site/languages/progress') {
        return json(progress(codes, server))
      }
      if (path === '/api/site/settings' && method === 'PATCH') {
        const next = withChanges(site, body)
        if (next.defaultLocale !== site.defaultLocale) {
          const language = progress(codes, server).languages.find(
            ({ code }) => code === next.defaultLocale,
          )
          if (!language || language.incomplete + language.incompleteInTrash) {
            return json({ code: 'DEFAULT_LANGUAGE_INCOMPLETE' }, 409)
          }
          server.changeDefaultLanguage(site.defaultLocale, next.defaultLocale)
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
      defaultLocale: 'ko',
      languages: [{ code: 'en', public: true }],
      missingTranslation: 'defaultLanguage',
      name: '',
      timeZone: 'Asia/Seoul',
    },
  }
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
  return {
    entriesInTrash: inTrash,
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
