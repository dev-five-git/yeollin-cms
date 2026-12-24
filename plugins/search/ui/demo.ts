import { json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

export const demo: PluginDemo = (server) => ({
  answer: ({ method, path, url }) => {
    if (path !== '/api/search' || method !== 'GET') return null
    const query = url.searchParams.get('q') ?? ''
    const status = url.searchParams.get('status') ?? ''
    const results = server
      .documents()
      .filter(
        (found) =>
          found.text.toLowerCase().includes(query.toLowerCase()) &&
          (status === '' || found.status === status),
      )
      .map(({ text: _, translations: _others, ...found }) => ({
        ...found,
        relevance: 1,
        subject: `${found.collection}:${found.id}`,
      }))
    const { items, page, pageSize } = pageOf(results, url, 20)
    return json({
      page,
      pageSize,
      query,
      results: items,
      total: results.length,
    })
  },
})
