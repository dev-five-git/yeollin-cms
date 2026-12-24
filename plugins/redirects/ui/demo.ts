import { DEMO_NOW, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

export const demo: PluginDemo = (server) => {
  let redirects: Array<Record<string, unknown>> = [
    {
      createdAt: '2026-08-29T04:00:00.000Z',
      createdBy: 'admin',
      destinationPath: '/welcome-to-yeollin',
      enabled: true,
      id: 'redirect-1',
      sourcePath: '/getting-started',
      updatedAt: '2026-08-29T04:00:00.000Z',
    },
    {
      createdAt: '2026-08-30T05:00:00.000Z',
      createdBy: 'admin',
      destinationPath: 'https://github.com/dev-five-git/yeollin-cms',
      enabled: false,
      id: 'redirect-2',
      sourcePath: '/source',
      updatedAt: '2026-08-31T05:00:00.000Z',
    },
  ]
  return {
    answer: ({ body, method, path }) => {
      if (path === '/api/redirects' && method === 'GET') {
        return json({ redirects })
      }
      if (path === '/api/redirects' && method === 'POST') {
        const redirect = {
          ...body,
          createdAt: DEMO_NOW,
          createdBy: 'demo-admin',
          id: `redirect-${server.next()}`,
          updatedAt: DEMO_NOW,
        }
        redirects.unshift(redirect)
        return json(redirect, 201)
      }
      const id = path.match(/^\/api\/redirects\/([^/]+)$/)?.[1]
      if (!id || id === 'settings') return null
      const redirect = redirects.find((entry) => entry.id === id)
      if (!redirect) return json({ error: 'Redirect not found.' }, 404)
      if (method === 'PUT') {
        Object.assign(redirect, body, { updatedAt: DEMO_NOW })
      }
      if (method === 'DELETE') {
        redirects = redirects.filter((item) => item !== redirect)
      }
      return json(redirect)
    },
  }
}
