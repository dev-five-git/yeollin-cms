import type { Showing, ShownItem } from '@/components/shown/shown'

import { daysAgo, DEMO_USER, type DemoServer, json } from './demo'
import { demoEntries, type DemoEntry, type DemoKind } from './demo-entries'
import type { DemoRequest } from './plugin-parts'

type Days = Pick<ShownItem, 'endsOn' | 'startsOn' | 'stopped'>

/** Something that the site shows, without what the server works out of it. */
export type DemoShown<Fields, Own> = DemoEntry<Fields, Days & Own>

interface Kind<Fields, Own> extends Omit<
  DemoKind<Fields, Days & Own>,
  'isShown' | 'newestFirst' | 'options' | 'ownOf' | 'restored' | 'state'
> {
  /** What someone has sent besides the title, the fields, and the days. */
  ownOf: (body: Record<string, unknown>) => Partial<Own>
}

/** A day at the site, which is in Seoul. */
export const demoDay = (after: number) =>
  new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Seoul' }).format(
    Date.now() + after * 86_400_000,
  )

/** The part of the server that shows something from one day to another. */
export function demoShown<Fields extends object, Own extends object>(
  server: DemoServer,
  kind: Kind<Fields, Own>,
) {
  type Item = DemoShown<Fields, Own>

  const showingOf = ({ endsOn, startsOn, stopped }: Item): Showing =>
    stopped || (endsOn && endsOn < demoDay(0))
      ? 'ended'
      : startsOn > demoDay(0)
        ? 'planned'
        : 'shown'
  const entries = demoEntries<Fields, Days & Own>(server, {
    ...kind,
    // Those that wait for their first day are finished as well.
    isShown: ({ stopped }) => !stopped,
    newestFirst: true,
    ownOf: ({ endsOn, startsOn, ...body }) =>
      ({
        ...kind.ownOf(body),
        ...(endsOn !== undefined && { endsOn: String(endsOn) || null }),
        ...(startsOn !== undefined && {
          startsOn: String(startsOn) || demoDay(0),
        }),
      }) as Partial<Days & Own>,
    restored: () =>
      ({
        stopped: { at: daysAgo(0), by: DEMO_USER, restored: true },
      }) as Partial<Days & Own>,
    state: (item) => ({ showing: showingOf(item) }),
  })
  const { answerOf, refused } = entries

  const make = (
    id: string,
    title: string,
    [startsOn, endsOn]: [string, string | null],
    fields: Fields,
    own: Own,
    english?: Parameters<typeof entries.make>[4],
  ) =>
    entries.make(
      id,
      title,
      fields,
      { ...own, endsOn, startsOn, stopped: null },
      english,
    )

  const answer = (
    request: DemoRequest,
    /** Of the list, and what its answer has besides. */
    {
      more = {},
      only = () => true,
    }: { more?: object; only?: (item: Item) => boolean } = {},
  ) => {
    const { body, method, path, url } = request
    const [id, action] = path.split('/').slice(3)
    const item = entries.items().find((one) => one.id === id)
    if (item && action === 'stop') {
      if (showingOf(item) !== 'shown') return refused('NOT_SHOWN')
      item.stopped = { at: daysAgo(0), by: DEMO_USER, restored: false }
      return json(answerOf(item))
    }
    if (item && action === 'show') {
      if (item.endsOn && item.endsOn < demoDay(0)) return refused('PERIOD_OVER')
      item.stopped = null
      return json(answerOf(item))
    }
    const wanted = url.searchParams.get('showing')
    return entries.answer(
      {
        ...request,
        body:
          !id && method === 'POST'
            ? { endsOn: '', startsOn: '', ...body }
            : body,
      },
      {
        found: entries
          .items()
          .filter((one) => only(one) && (!wanted || showingOf(one) === wanted)),
        more,
      },
    )
  }

  return { ...entries, answer, make }
}
