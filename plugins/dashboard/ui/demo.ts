import { DAY, json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { ArrangedShortcut, Shortcut } from './api'

interface Arrangement {
  shortcuts: Shortcut[]
  widgets: Array<{ id: string; shown: boolean }>
}

/** For something that a chart adds up, by its place among the others. */
const ofPart = (day: number, index: number) =>
  Math.max(0, ((day * 7 + index * 5) % 6) - 2 - index)

/**
 * The same count for the same date, whatever period it is part of. A chart that adds up
 * `parts` counts all of them.
 */
function countsOf(search: URLSearchParams, parts?: unknown[]) {
  const today = Date.parse(new Date().toLocaleDateString('sv-SE'))
  const to = search.get('to')
  const from = search.get('from')
  const last = to ? Date.parse(to) : today
  const count = from
    ? (last - Date.parse(from)) / DAY + 1
    : Number(search.get('days') ?? 30)
  const all = Array.from({ length: count * 2 }, (_, index) => {
    const time = last - (count * 2 - 1 - index) * DAY
    const day = time / DAY
    const counts = parts?.map((_part, place) => ofPart(day, place))
    return {
      count: counts?.reduce((sum, own) => sum + own, 0) ?? (day * 7) % 6,
      counts,
      date: new Date(time).toISOString().slice(0, 10),
    }
  })
  const shown = all.slice(count)
  return {
    days: shown.map(({ count, date }) => ({ count, date })),
    partCounts: (place: number) => shown.map(({ counts }) => counts?.[place]),
    previousTotal: all
      .slice(0, count)
      .reduce((sum, { count }) => sum + count, 0),
  }
}

export const demo: PluginDemo = (server) => {
  const installed = () => [
    ...server
      .widgets()
      .filter(({ offered }) => offered?.() ?? true)
      .map(({ data, id, path, plugin, title }) => ({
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
  /** Shortcuts that someone has seen when the dashboard was arranged. */
  let known: Set<string> | undefined
  const arranged = (saved: Shortcut[]): ArrangedShortcut[] => {
    const offers = new Map(server.shortcuts().map((one) => [one.id, one]))
    const link = (
      id: string,
      shown: boolean,
      placed: boolean,
    ): ArrangedShortcut => {
      const { address, kind, name, owner } = offers.get(id)!
      offers.delete(id)
      return {
        address,
        id,
        name: name.ko,
        new: !placed && !known?.has(id),
        offered: { kind, name, owner },
        placed,
        shown,
      }
    }
    const places = saved.flatMap((shortcut): ArrangedShortcut[] => {
      if (!shortcut.id.includes('.')) {
        return [{ ...shortcut, new: false, offered: null, placed: true }]
      }
      return offers.has(shortcut.id)
        ? [link(shortcut.id, shortcut.shown, true)]
        : []
    })
    return [
      ...places,
      ...[...offers.keys()].map((id) => link(id, false, false)),
    ]
  }
  return {
    answer: ({ method, path, url }) => {
      known ??= new Set(server.shortcuts().map(({ id }) => id))
      if (!path.startsWith('/api/dashboard') || method !== 'GET') return null
      const saved = server.settings.dashboard as unknown as Arrangement
      const shortcuts = arranged(saved.shortcuts)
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
          shortcuts: links.map(({ address, id, name, offered }) => ({
            address,
            id,
            name: offered?.name ?? { en: name, ko: name },
          })),
          widgets: widgets.filter(
            (widget) =>
              widget.shown && (widget.kind !== 'shortcuts' || links.length > 0),
          ),
        })
      }
      if (path === '/api/dashboard/arrangement') {
        return json({
          shortcutHelp: server.shortcutHelp(),
          shortcuts,
          widgets,
        })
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
          parts: null,
          previousTotal: null,
          title,
        })
      }
      const parts = widget.parts?.()
      const { days, partCounts, previousTotal } = countsOf(
        url.searchParams,
        parts?.items,
      )
      return json({
        chart: { days, note: widget.note ?? null, subject, unit },
        number: null,
        parts:
          parts && url.searchParams.get('parts') === 'true'
            ? {
                items: parts.items.map((part, place) => ({
                  ...part,
                  counts: partCounts(place),
                })),
                title: parts.title,
              }
            : null,
        previousTotal,
        title,
      })
    },
    // As someone arranged it. Widgets of plugins that are left out do not matter.
    settings: {
      shortcuts: [],
      widgets: [
        { id: 'forms.new-responses', shown: true },
        { id: 'boards.review-requests', shown: true },
        { id: 'content.draft-pages', shown: true },
        { id: 'media.usage', shown: true },
        { id: 'inquiries.waiting', shown: true },
        { id: 'forms.response-trend', shown: false },
        { id: 'boards.post-trend', shown: false },
        { id: 'inquiries.inquiry-trend', shown: false },
        { id: 'members.sign-up-trend', shown: false },
        { id: 'dashboard.shortcuts', shown: false },
      ],
    },
  }
}
