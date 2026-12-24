'use client'

import { queryOptions } from '@tanstack/react-query'

import type { Locale } from './locale'
import { changedSettings } from './settings'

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

export interface Arrangement {
  shortcuts: Shortcut[]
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
  /** What is counted, such as "form responses". */
  subject: WidgetText
  unit: WidgetText
}

/** A number of days up to today, or two dates that someone picked. */
export type Period = { days: number } | { from: string; to: string }

interface WidgetData {
  chart: ChartData | null
  number: NumberData | null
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
    request<{ shortcuts: Shortcut[]; widgets: WidgetSummary[] }>(''),
  queryKey: ['dashboard'],
  retry: (failures, error) => failures < 3 && mayRecover(error),
})

/** Every installed widget and shortcut, for the settings of the dashboard. */
export const arrangementQuery = queryOptions({
  queryFn: () => request<Arrangement>('/arrangement'),
  queryKey: ['dashboard', 'arrangement'],
})

const placesOf = ({ shortcuts, widgets }: Arrangement) => ({
  shortcuts,
  widgets: widgets.map(({ id, shown }) => ({ id, shown })),
})

/** Keeps what someone else changed since the arrangement was `opened`. */
export const saveArrangement = (opened: Arrangement, now: Arrangement) => {
  const widgets = opened.widgets.filter(({ placed }) => placed)
  return request('/settings', {
    body: JSON.stringify(
      changedSettings(placesOf({ ...opened, widgets }), placesOf(now)),
    ),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })
}

const widgetQuery = (id: string, search = '') =>
  queryOptions({
    queryFn: () =>
      request<WidgetData>(`/widgets/${encodeURIComponent(id)}${search}`),
    queryKey: ['dashboard', 'widget', id, search],
    // A failed widget offers to try again, so do not keep people waiting for it.
    retry: (failures, error) => failures < 1 && mayRecover(error),
  })

export const numberQuery = (id: string) => widgetQuery(id)

export const chartQuery = (id: string, period: Period) =>
  widgetQuery(
    id,
    'days' in period
      ? `?days=${period.days}`
      : `?from=${period.from}&to=${period.to}`,
  )

export const isOutside = (address: string) => address.startsWith('https://')

/** The server refuses the same addresses. */
export const isAddress = (address: string) =>
  /^(\/(?![/\\])|https:\/\/[^\s/\\?#.])[^\s\\]*$/.test(address)
