import { DEMO_NOW, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

const ROOT = '/api/example-memo-plugin'

export const demo: PluginDemo = (server) => {
  let memos: Array<Record<string, unknown>> = [
    {
      content:
        '이 데모는 브라우저 안에서만 돕니다. 메모를 추가하고, 고치고, 지워 보세요.',
      createdAt: '2026-09-01T02:10:00.000Z',
      id: 1,
      title: '데모에 오신 것을 환영합니다',
      updatedAt: '2026-09-01T02:10:00.000Z',
    },
    {
      content: '플러그인 하나에 API(Rust)와 화면(React)이 함께 들어 있습니다.',
      createdAt: '2026-08-31T09:20:00.000Z',
      id: 2,
      title: '플러그인의 구조',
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
