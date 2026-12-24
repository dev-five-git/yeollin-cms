'use client'

import { queryOptions } from '@tanstack/react-query'

import type { Locale } from '@/lib/locale'
import { OVERVIEW_KEY } from '@/lib/overview'
import { changedSettings, othersChanged } from '@/lib/settings'

export type WidgetText = Record<Locale, string>

export type WidgetKind = 'chart' | 'number' | 'shortcuts'

export interface WidgetSummary {
  id: string
  kind: WidgetKind
  /** Page the widget leads to. Shortcuts have pages of their own. */
  path: string | null
  title: WidgetText
}

export interface ArrangedWidget {
  id: string
  kind: WidgetKind
  /** Installed after the arrangement was last saved. */
  new: boolean
  /** Has a place in the saved arrangement. */
  placed: boolean
  /** Name of the plugin that offers it. */
  plugin: string
  shown: boolean
  title: WidgetText
}

export interface Shortcut {
  /** A page of the admin, or an outside `https` address. */
  address: string
  id: string
  name: string
  shown: boolean
}

/** A shortcut as the dashboard shows it. */
export interface ShownShortcut {
  address: string
  id: string
  name: WidgetText
}

export interface ArrangedShortcut extends Shortcut {
  /** Offered since the arrangement was last saved. */
  new: boolean
  /** Set if a plugin offers it. It comes and goes with its `owner`, such as a board. */
  offered: {
    /** What the owner is, such as "board". */
    kind: WidgetText
    name: WidgetText
    /** What the owner is called. */
    owner: WidgetText
  } | null
  /** Has a place in the saved arrangement. */
  placed: boolean
}

export interface Arrangement {
  /** When shortcuts of plugins come and go. */
  shortcutHelp: WidgetText[]
  shortcuts: ArrangedShortcut[]
  widgets: ArrangedWidget[]
}

export interface NumberData {
  note: WidgetText | null
  unit: WidgetText
  value: number
}

export interface DayCount {
  /** Calendar date of the site, such as 2026-12-23. */
  date: string
  count: number
}

export interface ChartData {
  /** One entry for every day of the period, oldest first. */
  days: DayCount[]
  /** What people should know about the count, such as what it leaves out. */
  note: WidgetText | null
  /** What is counted, such as "form responses". */
  subject: WidgetText
  unit: WidgetText
}

/** A number of days up to today, or two dates that someone picked. */
export type Period = { days: number } | { from: string; to: string }

/** What a chart adds up, such as every board. */
export interface ChartParts {
  items: {
    /** One for every day of the chart. */
    counts: number[]
    id: string
    name: WidgetText
  }[]
  /** What one of them is, such as "board". */
  title: WidgetText
}

interface WidgetData {
  chart: ChartData | null
  number: NumberData | null
  /** Only if they were asked for. */
  parts: ChartParts | null
  previousTotal: number | null
  title: WidgetText
}

export class DashboardError extends Error {
  constructor(readonly status: number) {
    super(`dashboard answered ${status}`)
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/dashboard${path}`, init)
  if (!response.ok) throw new DashboardError(response.status)
  return response.json()
}

/** Only trouble on the way or on the server is worth another try. */
const mayRecover = (error: Error) =>
  !(error instanceof DashboardError && error.status < 500)

/** Which widgets to show. Their data loads one by one. */
export const dashboardQuery = queryOptions({
  queryFn: () =>
    request<{ shortcuts: ShownShortcut[]; widgets: WidgetSummary[] }>(''),
  queryKey: OVERVIEW_KEY,
  retry: (failures, error) => failures < 3 && mayRecover(error),
})

/** Every installed widget and shortcut, for the settings of the dashboard. */
export const arrangementQuery = queryOptions({
  queryFn: () => request<Arrangement>('/arrangement'),
  queryKey: [...OVERVIEW_KEY, 'arrangement'],
})

/** What the server keeps of an arrangement. */
interface Places {
  shortcuts: Shortcut[]
  widgets: { id: string; shown: boolean }[]
}

const placesOf = ({
  shortcuts,
  widgets,
}: Pick<Arrangement, 'shortcuts' | 'widgets'>): Places => ({
  shortcuts: shortcuts.map(({ address, id, name, shown }) => ({
    address,
    id,
    name,
    shown,
  })),
  widgets: widgets.map(({ id, shown }) => ({ id, shown })),
})

const isPlaced = ({ placed }: { placed: boolean }) => placed

/** Answers whether someone else changed something since it was `opened`. */
export async function saveArrangement(
  opened: Arrangement,
  now: Arrangement,
): Promise<boolean> {
  const before = placesOf({
    shortcuts: opened.shortcuts.filter(isPlaced),
    widgets: opened.widgets.filter(isPlaced),
  })
  const changes = changedSettings(before, placesOf(now))
  const { shortcuts, widgets } = await request<Places>('/settings', {
    body: JSON.stringify(changes),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })
  // The server also keeps the places of what no plugin offers any more.
  const installed = new Set(now.widgets.map(({ id }) => id))
  const offered = new Map(
    now.shortcuts.filter((one) => one.offered).map((one) => [one.id, one]),
  )
  const saved = {
    shortcuts: shortcuts.flatMap((shortcut) => {
      if (!shortcut.id.includes('.')) return [shortcut]
      const offer = offered.get(shortcut.id)
      // It may have had another name when it was saved.
      return offer
        ? [{ ...shortcut, address: offer.address, name: offer.name }]
        : []
    }),
    widgets: widgets.filter(({ id }) => installed.has(id)),
  }
  return othersChanged(before, saved, changes)
}

const widgetQuery = (id: string, search = '') =>
  queryOptions({
    queryFn: () =>
      request<WidgetData>(`/widgets/${encodeURIComponent(id)}${search}`),
    queryKey: [...OVERVIEW_KEY, 'widget', id, search],
    // A failed widget offers to try again, so do not keep people waiting for it.
    retry: (failures, error) => failures < 1 && mayRecover(error),
  })

export const numberQuery = (id: string) => widgetQuery(id)

const searchOf = (period: Period) =>
  'days' in period
    ? `?days=${period.days}`
    : `?from=${period.from}&to=${period.to}`

export const chartQuery = (id: string, period: Period) =>
  widgetQuery(id, searchOf(period))

/** Also with what each part contributes. */
export const detailQuery = (id: string, period: Period) =>
  widgetQuery(id, `${searchOf(period)}&parts=true`)

export const isOutside = (address: string) => address.startsWith('https://')

/** The server refuses the same addresses. */
export const isAddress = (address: string) =>
  /^(\/(?![/\\])|https:\/\/[^\s/\\?#.])[^\s\\]*$/.test(address)
