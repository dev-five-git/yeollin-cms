import { DEMO_NOW, DEMO_USER, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import { readable } from './address'

const BASE_PATH = import.meta.env.VITE_YEOLLIN_BASE_PATH ?? ''

const RESERVED = /^\/(api|health|favicon\.ico|static|_next|src|df)(\/|$)/

const rule = (
  id: number,
  sourcePath: string,
  destinationPath: string,
  enabled = true,
) => ({
  createdAt: DEMO_NOW,
  createdBy: DEMO_USER,
  destinationPath,
  enabled,
  id: `redirect-${id}`,
  sourcePath,
  updatedAt: DEMO_NOW,
})

type Rule = ReturnType<typeof rule>

/** The path as it is kept, or nothing for what is not one. */
const pathOf = (address: string) => {
  const path = readable(address.split(/[?#]/)[0])
  return /^\/(?!\/)\S*$/.test(path) ? path.replace(/(?<=.)\/$/, '') : null
}

export const demo: PluginDemo = (server) => {
  let rules = [
    rule(1, '/getting-started', '/welcome-to-yeollin'),
    rule(2, '/notice/2025-holiday', '/notice/holiday'),
    rule(3, '/old-gallery', 'https://gallery.example.com', false),
  ]

  /** Code of what is wrong, as the server tells it. */
  const problemOf = async (wanted: Rule) => {
    const source = pathOf(wanted.sourcePath)
    if (!source || /[?#]/.test(wanted.sourcePath)) return 'SOURCE_INVALID'
    if (source === '/') return 'SOURCE_HOME'
    if (RESERVED.test(source)) return 'SOURCE_RESERVED'
    // Every page of the admin is a file of the demo.
    const page = await fetch(BASE_PATH + source, { method: 'HEAD' })
    if (page.ok) return 'SOURCE_ADMIN_PAGE'
    const taken = rules.some(
      ({ id, sourcePath }) => id !== wanted.id && sourcePath === source,
    )
    if (taken) return 'SOURCE_TAKEN'
    let next = pathOf(wanted.destinationPath)
    if (!next && !/^https:\/\/[^/?#\s]\S*$/.test(wanted.destinationPath)) {
      return 'DESTINATION_INVALID'
    }
    if (next === source) return 'SAME_ADDRESS'
    wanted.sourcePath = source
    wanted.destinationPath = readable(wanted.destinationPath)
    for (let left = rules.length; wanted.enabled && next && left > 0; left--) {
      const following = rules.find(
        ({ enabled, sourcePath }) => enabled && sourcePath === next,
      )
      next = following ? pathOf(following.destinationPath) : null
      if (next === source) return 'REDIRECT_LOOP'
    }
  }

  const answer = async (id: string, body: Partial<Rule>) => {
    const old = rules.find((entry) => entry.id === id)
    const wanted = { ...(old ?? rule(server.next(), '', '')), ...body }
    const code =
      old && Object.keys(body).join() === 'enabled' && !body.enabled
        ? undefined
        : await problemOf(wanted)
    if (code) {
      const usedBy = pathOf(wanted.sourcePath)
      return json({ code, error: code, usedBy }, 400)
    }
    rules = [...rules.filter((entry) => entry !== old), wanted]
    return json(wanted)
  }

  return {
    answer: ({ body, method, path, url }) => {
      const id = path.match(/^\/api\/redirects(?:\/([^/]+))?$/)
      if (!id || id[1] === 'settings') return null
      if (method === 'GET') {
        const search = readable(
          url.searchParams.get('search') ?? '',
        ).toLowerCase()
        const found = rules
          .filter(({ destinationPath, sourcePath }) =>
            [sourcePath, destinationPath].some((address) =>
              address.toLowerCase().includes(search),
            ),
          )
          .sort((a, b) => (a.sourcePath < b.sourcePath ? -1 : 1))
        const { items, ...page } = pageOf(found, url, 20)
        return json({ ...page, redirects: items, total: found.length })
      }
      if (method === 'POST') return answer('', body)
      if (!rules.some((entry) => entry.id === id[1])) {
        return json({ code: 'NOT_FOUND', error: 'Redirect not found' }, 404)
      }
      if (method === 'PATCH') return answer(id[1], body)
      rules = rules.filter((entry) => entry.id !== id[1])
      return json({ deletedId: id[1], success: true })
    },
  }
}
