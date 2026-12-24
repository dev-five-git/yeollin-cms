import { DEMO_ADDRESS, DEMO_USER, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import {
  AUDIT_ACTIONS,
  type AuditAction,
  type AuditRecord,
  RECORD_KINDS,
  type RecordKind,
  type Retention,
} from './api'

type Row = AuditRecord & { kind: RecordKind }

const dayOf = (value: string) =>
  new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeZone: 'Asia/Seoul',
  }).format(new Date(value))

export const demo: PluginDemo = (server) => {
  let rows: Row[] | undefined
  /** What the plugins tell, once all of them are there. */
  const told = () =>
    (rows ??= server
      .records()
      .map(
        ({ action, address = DEMO_ADDRESS, hours, ...record }, index): Row => ({
          ...record,
          action: action as AuditAction,
          address,
          createdAt: new Date(Date.now() - hours * 3_600_000).toISOString(),
          id: 4000 - index,
        }),
      ))

  return {
    answer: ({ body, method, path, url }) => {
      if (!path.startsWith('/api/audit-log')) return null
      const settings = server.settings['audit-log'] as unknown as Retention
      const people = server.people()
      const conditions: Record<string, unknown> =
        method === 'POST' ? body : Object.fromEntries(url.searchParams)
      const text = (name: string) => String(conditions[name] ?? '')
      const kind = RECORD_KINDS.find((known) => known === conditions.kind)
      const matches = (row: Row) =>
        (!kind || row.kind === kind) &&
        (!text('actor') || row.actor === text('actor')) &&
        (!text('action') || row.action === text('action')) &&
        (!text('from') || dayOf(row.createdAt) >= text('from')) &&
        (!text('to') || dayOf(row.createdAt) <= text('to')) &&
        [
          JSON.stringify(row.payload),
          people[String(row.payload.username)] ?? '',
        ]
          .join(' ')
          .toLowerCase()
          .includes(text('search').toLowerCase())

      if (path === '/api/audit-log' && method === 'GET') {
        const found = told().filter(matches)
        const { items, page, pageSize } = pageOf(found, url, 20)
        return json({
          ...settings,
          events: items,
          page,
          pageSize,
          people,
          total: found.length,
        })
      }
      if (path === '/api/audit-log/expiring') {
        const shorter = Number(conditions.accessYears) < settings.accessYears
        return json({ records: shorter ? 1240 : 0 })
      }
      if (path !== '/api/audit-log/export' || method !== 'POST' || !kind) {
        return null
      }
      const events = told().filter(matches)
      told().unshift({
        action: AUDIT_ACTIONS.personal[1],
        actor: DEMO_USER,
        address: DEMO_ADDRESS,
        createdAt: new Date().toISOString(),
        id: server.next() + 4000,
        kind: 'personal',
        name: 'audit-log.exported',
        payload: {
          count: events.length,
          from: conditions.from,
          kind,
          reason: conditions.reason,
          reasonDetail: conditions.reasonDetail,
          searched: Boolean(text('search')),
          to: conditions.to,
        },
      })
      return json({ events, people })
    },
    settings: { accessYears: 1, changeYears: 3 },
  }
}
