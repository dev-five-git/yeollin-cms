import { DAY, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { TakenSlug } from './api'

export const demo: PluginDemo = (server) => {
  const drop = (id: string) =>
    server.deleted.splice(
      server.deleted.findIndex((item) => item.id === id),
      1,
    )

  const list = (url: URL) => {
    const read = (name: string) => url.searchParams.get(name) ?? ''
    const later = read('order') === 'asc' ? 1 : -1
    const found = server.deleted
      .filter(
        ({ kind, name }) =>
          (!read('kind') || kind === read('kind')) &&
          name.toLowerCase().includes(read('search').toLowerCase()),
      )
      .sort((a, b) => later * (a.deletedAt < b.deletedAt ? -1 : 1))
    const { items, page, pageSize } = pageOf(found, url, 20)
    return json({
      items: items.map(({ deletedAt, deletedBy, id, kind, name }) => ({
        deletedAt,
        deletedBy,
        expiresAt: new Date(Date.parse(deletedAt) + 30 * DAY).toISOString(),
        id,
        kind,
        name,
      })),
      kinds: server.trashKinds(),
      page,
      pageSize,
      total: found.length,
    })
  }

  const restore = (ids: string[], slug?: string) => {
    const restored: string[] = []
    const taken: TakenSlug[] = []
    for (const item of server.deleted.filter(({ id }) => ids.includes(id))) {
      const inUse = item.restore(slug)
      if (inUse) {
        taken.push({ id: item.id, name: item.name, ...inUse })
        continue
      }
      drop(item.id)
      restored.push(item.id)
    }
    return json({ restored, taken })
  }

  return {
    answer: ({ body, method, path, url }) => {
      if (path === '/api/trash' && method === 'GET') return list(url)
      const ids = (body.ids ?? []) as string[]
      if (path === '/api/trash/purge') {
        const chosen = server.deleted.filter(({ id }) => ids.includes(id))
        chosen.forEach(({ id }) => drop(id))
        return json({ purged: chosen.length })
      }
      if (path === '/api/trash/restore') {
        return restore(ids, body.slug as string | undefined)
      }
      return null
    },
    restoresDeleted: true,
  }
}
