import { json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'
import type { Logo } from '@/lib/site'

import { type Background, BACKGROUNDS, type LogoFile } from './api'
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
    answer: ({ file, method, path }) => {
      if (path === '/api/site/public' && method === 'GET') {
        const { dark, light } = files()
        return json({
          ...server.settings.site,
          logoDark: dark,
          logoLight: light,
        })
      }
      if (path === '/api/site/languages') return json(['ko', 'en'])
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
      name: '',
      timeZone: 'Asia/Seoul',
    },
  }
}
