import { json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

export const demo: PluginDemo = (server) => ({
  answer: ({ method, path }) => {
    if (path === '/api/site/public' && method === 'GET') {
      return json(server.settings.site)
    }
    if (path === '/api/site/languages') return json(['ko', 'en'])
  },
  settings: {
    defaultLocale: 'ko',
    languages: [{ code: 'en', public: true }],
    name: '',
    timeZone: 'Asia/Seoul',
  },
})
