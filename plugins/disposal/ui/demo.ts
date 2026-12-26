import { daysAgo, DEMO_USER, type DemoDisposed, json, pageOf } from '@/lib/demo'
import type { Locale } from '@/lib/locale'
import type { DemoRecord, PluginDemo } from '@/lib/plugin-parts'
import { RETENTION_MONTHS } from '@/lib/retention'

const refuse = (code: string, status = 400) =>
  json({ code, error: 'The demo refused the request.' }, status)

/** At three at night of the site, so many days ago. */
const night = (days: number) => `${daysAgo(days).slice(0, 10)}T18:00:00.000Z`

const TITLES: Record<string, Record<Locale, string>> = {
  forms: { en: 'Form responses', ko: '폼 응답' },
  members: { en: 'Members who left', ko: '탈퇴 회원 정보' },
}

const past = (): DemoDisposed[] => {
  const line = (
    at: string,
    kind: string,
    items: number,
    reason: string,
    actor: string | null = null,
    detail: string | null = null,
  ) => ({
    actor,
    at,
    byItself: !actor,
    detail,
    items,
    kind,
    reason,
    title: TITLES[kind],
  })
  return [
    line(daysAgo(0.4), 'members', 5, 'left'),
    line(daysAgo(1.7), 'members', 1, 'left', DEMO_USER),
    line(night(13), 'members', 12, 'expired'),
    line(night(26), 'forms', 86, 'expired'),
    line(daysAgo(35.5), 'members', 1, 'request', DEMO_USER),
    line(daysAgo(42.2), 'forms', 3, 'other', 'editor', '시험 접수로 넣은 응답'),
  ]
}

const records: DemoRecord[] = [
  {
    action: 'deleted',
    actor: DEMO_USER,
    hours: 35.5 * 24,
    kind: 'personal',
    name: 'disposal.erased',
    payload: {
      items: 1,
      kind: 'members',
      reason: 'request',
      title: TITLES.members,
    },
  },
  {
    action: 'settingsChanged',
    actor: DEMO_USER,
    hours: 70 * 24,
    kind: 'change',
    name: 'disposal.period_changed',
    payload: {
      after: 6,
      before: 0,
      kind: 'members',
      title: TITLES.members,
    },
  },
]

export const demo: PluginDemo = (server) => {
  server.disposed.push(...past())
  /** What goes soonest unless someone has chosen another period comes first. */
  const kinds = () =>
    server
      .disposalKinds()
      .sort((a, b) => Number(Boolean(b.atOnce)) - Number(Boolean(a.atOnce)))
  const find = (name: unknown) => kinds().find((kind) => kind.name === name)

  const periods = () =>
    json({
      periods: kinds().map((kind) => ({
        after: kind.after,
        atOnce: kind.atOnce,
        endless: kind.endless,
        exceptions: kind.exceptions
          ? {
              ...kind.exceptions,
              count: kind.exceptions.count(kind.months),
            }
          : null,
        from: kind.from,
        intake: kind.intake ?? null,
        kind: kind.name,
        months: kind.months,
        title: kind.title,
      })),
    })

  return {
    answer: ({ body, method, path, url }) => {
      const part = path.match(/^\/api\/disposal\/([a-z]+)$/)?.[1]
      if (part === 'periods' && method === 'PATCH') {
        const chosen = body.periods as {
          kind: string
          months?: number | null
        }[]
        for (const { kind: name, months = null } of chosen) {
          const kind = find(name)
          const fits = months ? RETENTION_MONTHS.includes(months) : kind
          if (!kind || !fits) return refuse('UNKNOWN_PERIOD')
          kind.months = months
          kind.schedule()
        }
        return periods()
      }
      if (part === 'periods') return periods()
      if (part === 'outlook') {
        const months = url.searchParams.get('months')
        const kind = find(url.searchParams.get('kind'))
        if (!kind) return refuse('UNKNOWN_KIND')
        return json(kind.foresee(months === null ? null : Number(months)))
      }
      if (part === 'upcoming') {
        const lines = kinds()
          .flatMap((kind) =>
            kind.list().map((line) => ({ ...line, kind: kind.name })),
          )
          .sort((a, b) => a.on.localeCompare(b.on))
        return json({
          ...pageOf(lines, url, 20),
          itemCount: lines.reduce((sum, { items }) => sum + items, 0),
          total: lines.length,
        })
      }
      if (part === 'history') {
        const { disposed } = server
        return json({ ...pageOf(disposed, url, 20), total: disposed.length })
      }
      if (part === 'erase' && method === 'POST') {
        const { detail = null, id, kind: name, reason, until = null } = body
        const kind = find(name)
        const items = kind?.erase(String(id), until as number | null) ?? 0
        if (!kind || items === 0) return refuse('GONE_ALREADY', 404)
        server.disposed.unshift({
          actor: DEMO_USER,
          at: new Date().toISOString(),
          byItself: false,
          detail: detail as string | null,
          items,
          kind: kind.name,
          reason: String(reason),
          title: kind.title,
        })
        return json({ items })
      }
      return null
    },
    records,
  }
}
