import { DEMO_NOW, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

const ROOT = '/api/example-memo-plugin'

export const demo: PluginDemo = (server) => {
  let memos: Array<Record<string, unknown>> = [
    {
      content:
        'The GitHub Pages demo runs entirely in the browser. Try creating, editing, and deleting this memo.',
      createdAt: '2026-09-01T02:10:00.000Z',
      id: 1,
      title: 'Welcome to the interactive demo',
      updatedAt: '2026-09-01T02:10:00.000Z',
    },
    {
      content:
        'Plugins package Axum routes and vinext UI together in one Rust crate.',
      createdAt: '2026-08-31T09:20:00.000Z',
      id: 2,
      title: 'Plugin architecture',
      updatedAt: '2026-08-31T09:20:00.000Z',
    },
  ]
  return {
    answer: ({ body, method, path }) => {
      if (path === ROOT && method === 'GET') return json({ memos })
      if (path === ROOT && method === 'POST') {
        const memo = {
          ...body,
          createdAt: DEMO_NOW,
          id: server.next(),
          updatedAt: DEMO_NOW,
        }
        memos.unshift(memo)
        return json(memo, 201)
      }
      const id = path.match(/^\/api\/example-memo-plugin\/(\d+)$/)?.[1]
      if (!id) return null
      const memo = memos.find((entry) => entry.id === Number(id))
      if (!memo) return json({ error: 'Memo not found.' }, 404)
      if (method === 'PATCH') {
        Object.assign(memo, body, { updatedAt: DEMO_NOW })
      }
      if (method === 'DELETE') memos = memos.filter((item) => item !== memo)
      return json(memo)
    },
  }
}
