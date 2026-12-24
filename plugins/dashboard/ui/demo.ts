import { DAY, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { Shortcut } from './api'

interface Arrangement {
  shortcuts: Shortcut[]
  widgets: Array<{ id: string; shown: boolean }>
}

/** The same count for the same date, whatever period it is part of. */
function countsOf(search: URLSearchParams) {
  const today = Date.parse(new Date().toLocaleDateString('sv-SE'))
  const to = search.get('to')
  const from = search.get('from')
  const last = to ? Date.parse(to) : today
  const count = from
    ? (last - Date.parse(from)) / DAY + 1
    : Number(search.get('days') ?? 30)
  const all = Array.from({ length: count * 2 }, (_, index) => {
    const time = last - (count * 2 - 1 - index) * DAY
    return {
      count: ((time / DAY) * 7) % 6,
      date: new Date(time).toISOString().slice(0, 10),
    }
  })
  return {
    days: all.slice(count),
    previousTotal: all
      .slice(0, count)
      .reduce((sum, { count }) => sum + count, 0),
  }
}

export const demo: PluginDemo = (server) => {
  const installed = () => [
    ...server.widgets().map(({ data, id, path, plugin, title }) => ({
      id,
      kind: data ? 'number' : 'chart',
      path: path ?? `/dashboard/widget?id=${id}`,
      plugin,
      title,
    })),
    {
      id: 'dashboard.shortcuts',
      kind: 'shortcuts',
      path: null,
      plugin: 'dashboard',
      title: { en: 'Shortcuts', ko: '바로가기' },
    },
  ]
  return {
    answer: ({ method, path, url }) => {
      if (!path.startsWith('/api/dashboard') || method !== 'GET') return null
      const saved = server.settings.dashboard as unknown as Arrangement
      const { shortcuts } = saved
      const shown = new Map(saved.widgets.map((item) => [item.id, item.shown]))
      const order = saved.widgets.map((item) => item.id)
      const widgets = installed()
        .sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
        .map((widget) => ({
          ...widget,
          new: false,
          placed: shown.has(widget.id),
          shown: shown.get(widget.id) ?? widget.kind === 'number',
        }))

      if (path === '/api/dashboard') {
        const links = shortcuts.filter((shortcut) => shortcut.shown)
        return json({
          shortcuts: links,
          widgets: widgets.filter(
            (widget) =>
              widget.shown && (widget.kind !== 'shortcuts' || links.length > 0),
          ),
        })
      }
      if (path === '/api/dashboard/arrangement') {
        return json({ shortcuts, widgets })
      }
      const widget = server
        .widgets()
        .find(
          ({ id }) =>
            path === `/api/dashboard/widgets/${encodeURIComponent(id)}`,
        )
      if (!widget) return null
      const { data, subject, title, unit } = widget
      if (data) {
        return json({
          chart: null,
          number: { ...data(), unit },
          previousTotal: null,
          title,
        })
      }
      const { days, previousTotal } = countsOf(url.searchParams)
      return json({
        chart: { days, subject, unit },
        number: null,
        previousTotal,
        title,
      })
    },
    // As someone arranged it. Widgets of plugins that are left out do not matter.
    settings: {
      shortcuts: [],
      widgets: [
        { id: 'forms.new-responses', shown: true },
        { id: 'content.draft-pages', shown: true },
        { id: 'media.usage', shown: true },
        { id: 'forms.response-trend', shown: false },
        { id: 'dashboard.shortcuts', shown: false },
      ],
    },
  }
}
