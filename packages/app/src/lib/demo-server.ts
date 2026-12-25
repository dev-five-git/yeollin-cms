import { parts } from '@/plugin-parts/demo'

import { type DemoServer, json } from './demo'
import type { DemoAnswers, DemoRequest } from './plugin-parts'
import { withChanges } from './settings'

const BASE_PATH = import.meta.env.VITE_YEOLLIN_BASE_PATH ?? ''

function bodyOf(init?: RequestInit): Record<string, unknown> {
  if (typeof init?.body !== 'string') return {}
  try {
    const value = JSON.parse(init.body) as unknown
    return typeof value === 'object' && value !== null
      ? (value as Record<string, unknown>)
      : {}
  } catch {
    return {}
  }
}

/** Puts the plugins of the build together, as the server does. */
function start() {
  const plugins: Record<string, DemoAnswers> = {}
  const all = () => Object.values(plugins)
  let last = 100
  const server: DemoServer = {
    changeDefaultLanguage: (from, to) =>
      all().forEach((plugin) => plugin.changeDefaultLanguage?.(from, to)),
    deleted: [],
    disposalKinds: () => all().flatMap((plugin) => plugin.disposalKinds ?? []),
    disposed: [],
    documents: () => all().flatMap((plugin) => plugin.documents?.() ?? []),
    keepsDeleted: () => all().some((plugin) => plugin.restoresDeleted),
    mails: () => all().flatMap((plugin) => plugin.mails ?? []),
    names: () => all().flatMap((plugin) => plugin.names?.() ?? []),
    next: () => ++last,
    people: () =>
      Object.assign({}, ...all().map((plugin) => plugin.people?.() ?? {})),
    records: () =>
      all()
        .flatMap((plugin) => plugin.records ?? [])
        .sort((a, b) => a.hours - b.hours),
    settings: {},
    shortcutHelp: () => all().flatMap((plugin) => plugin.shortcutHelp ?? []),
    shortcuts: () => all().flatMap((plugin) => plugin.shortcuts?.() ?? []),
    trashKinds: () => all().flatMap((plugin) => plugin.trashKinds ?? []),
    widgets: () =>
      Object.entries(plugins).flatMap(([plugin, { widgets = [] }]) =>
        widgets.map((widget) => ({ ...widget, plugin })),
      ),
  }
  for (const [name, demo] of Object.entries(parts)) {
    plugins[name] = demo(server)
    server.settings[name] = plugins[name].settings ?? {}
  }
  let hiddenMenus: string[] = []

  /** What the server does for every plugin. */
  const own = ({ body, method, path }: DemoRequest) => {
    if (path === '/api/menus/hidden') return json(hiddenMenus)
    // The plugin that sends mails answers it, if there is one.
    if (path === '/api/mail-state') return json({ state: null })
    const hidden = path.match(/^\/api\/plugins\/([^/]+)\/menu$/)?.[1]
    if (hidden && method === 'PUT') {
      hiddenMenus = hiddenMenus.filter((name) => name !== hidden)
      if (!body.shown) hiddenMenus.push(hidden)
      return json(hiddenMenus)
    }
    const plugin = path.match(/^\/api\/([^/]+)\/settings$/)?.[1]
    if (!plugin) return null
    const settings = server.settings[plugin] ?? {}
    if (method === 'PATCH') {
      server.settings[plugin] = withChanges(settings, body)
    }
    return json(server.settings[plugin] ?? settings)
  }

  return async (request: DemoRequest) => {
    for (const { answer } of all()) {
      const response = answer?.(request)
      if (response) return response
    }
    const { method, path } = request
    return (
      own(request) ??
      json(
        { error: `No demo response is registered for ${method} ${path}.` },
        404,
      )
    )
  }
}

let installed = false

/** Answers in the browser instead of a server, for the public demo. */
export function installDemo(): void {
  if (installed || typeof window === 'undefined') return
  installed = true
  const answer = start()
  const nativeFetch = window.fetch.bind(window)
  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const rawUrl = input instanceof Request ? input.url : String(input)
    const url = new URL(rawUrl, window.location.origin)
    const path = url.pathname.startsWith(`${BASE_PATH}/`)
      ? url.pathname.slice(BASE_PATH.length)
      : url.pathname
    if (path !== '/api' && !path.startsWith('/api/')) {
      return nativeFetch(input, init)
    }
    const file = init?.body instanceof FormData ? init.body.get('file') : null
    return answer({
      body: bodyOf(init),
      file: file instanceof File ? file : null,
      method: (
        init?.method ?? (input instanceof Request ? input.method : 'GET')
      ).toUpperCase(),
      path,
      url,
    })
  }
}
