import { DAY, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { BlockedItem, TakenSlug } from './api'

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
    const blocked: BlockedItem[] = []
    // What others belong to comes first, as on the server.
    const waiting = [...ids, ...ids]
    waiting.forEach((id, index) => {
      const item = server.deleted.find((other) => other.id === id)
      const known = [...taken, ...blocked].some((other) => other.id === id)
      if (!item || known) return
      const { name } = item
      const problem = item.restore(slug)
      if (!problem) {
        drop(id)
        restored.push(id)
      } else if ('slug' in problem) {
        taken.push({ id, name, ...problem })
      } else if (index >= ids.length) {
        const first = server.deleted.find(
          (other) => other.id === problem.first?.id,
        )
        blocked.push({
          ...problem,
          first:
            problem.first && first
              ? { ...problem.first, kind: first.kind, name: first.name }
              : null,
          id,
          name,
          open: problem.open ?? null,
        })
      }
    })
    return json({ blocked, restored, taken })
  }

  return {
    answer: ({ body, method, path, url }) => {
      if (path === '/api/trash' && method === 'GET') return list(url)
      const ids = (body.ids ?? []) as string[]
      if (path === '/api/trash/losses') {
        const notes = server.trashKinds().flatMap(({ losses, name }) => {
          const items = server.deleted
            .filter(({ id, kind }) => kind === name && ids.includes(id))
            .map(({ id }) => id)
          return (items.length > 0 && losses?.(items, ids)) || []
        })
        return json({ notes })
      }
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
