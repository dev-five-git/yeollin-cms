import type { Showing, ShownItem } from '@/components/shown/shown'

import type { LanguageState } from './content'
import type { ContentEdit } from './content-edit'
import {
  daysAgo,
  DEMO_USER,
  type DemoDeleted,
  type DemoServer,
  json,
  pageOf,
} from './demo'
import type { Locale } from './locale'
import type { DemoAnswers, DemoRequest } from './plugin-parts'

/** What people write in one language. */
export interface DemoText<Fields> {
  fields: Fields
  title: string
}

interface Translation<Fields> extends DemoText<Fields> {
  complete: boolean
  revision: number
  sourceRevision: number
  updatedAt: string
  updatedBy: string
}

/** Something that the site shows, without what the server works out of it. */
export type DemoShown<Fields, Own> = DemoText<Fields> &
  Omit<ShownItem, 'languages' | 'showing'> &
  Own & {
    textChangedAt: string | null
    translations: Record<string, Translation<Fields>>
  }

interface Kind<Fields, Own> {
  /** What a translation begins with. */
  begin: (text: DemoText<Fields>) => DemoText<Fields>
  /** Also the name of its list in answers, and the last part of its address. */
  collection: string
  /** Neighbors in the order. All of them if it is left out. */
  group?: (item: DemoShown<Fields, Own>) => string
  isWritten: (text: DemoText<Fields>) => boolean
  label: Record<Locale, string>
  /** What the public API and the admin call the title, if not that. */
  named?: 'name'
  /** What someone has sent besides the title, the fields, and the days. */
  ownOf: (body: Record<string, unknown>) => Partial<Own>
  restoredNote: Record<Locale, string>
  severalNote: Record<Locale, string>
  /** What translators work from. */
  source: (text: DemoText<Fields>) => unknown
  /** What people can look for. */
  words: (fields: Fields) => string
}

const UNTOUCHED: ContentEdit = { editedAt: null, editedBy: null, revision: 0 }
const next = (edit: ContentEdit, at: string): ContentEdit => ({
  editedAt: at,
  editedBy: DEMO_USER,
  revision: edit.revision + 1,
})

/** A day at the site, which is in Seoul. */
export const demoDay = (after: number) =>
  new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Seoul' }).format(
    Date.now() + after * 86_400_000,
  )

/** Lets an item change places with the one beside it. */
export function swap<Item>(items: Item[], item: Item, other?: Item) {
  if (!other) return false
  const [from, to] = [items.indexOf(item), items.indexOf(other)]
  items[from] = other
  items[to] = item
  return true
}

/** The part of the server that shows something from one day to another. */
export function demoShown<Fields extends object, Own extends object>(
  server: DemoServer,
  kind: Kind<Fields, Own>,
) {
  type Item = DemoShown<Fields, Own>
  const { collection, group = () => '', source } = kind
  const trashKind = `content.${collection}`
  /** In the order in which visitors see them. */
  let items: Item[] = []

  const make = (
    id: string,
    title: string,
    [startsOn, endsOn]: [string, string | null],
    fields: Fields,
    own: Own,
    english?: Partial<Translation<Fields>>,
  ) => {
    const at = daysAgo(6)
    return {
      ...own,
      contentEdit: UNTOUCHED,
      endsOn,
      fields,
      id,
      optionsEdit: UNTOUCHED,
      sourceRevision: 0,
      startsOn,
      stopped: null,
      textChangedAt: null,
      title,
      translations: english
        ? {
            en: {
              complete: true,
              fields,
              revision: 1,
              sourceRevision: 0,
              title: '',
              updatedAt: at,
              updatedBy: 'editor',
              ...english,
            },
          }
        : {},
      updatedAt: at,
      updatedBy: DEMO_USER,
    } as Item
  }

  const languages = () => {
    const { defaultLocale, languages: others = [] } = (server.settings.site ??
      {}) as { defaultLocale?: string; languages?: { code: string }[] }
    return [
      ...new Set([defaultLocale ?? 'ko', ...others.map(({ code }) => code)]),
    ]
  }
  const showingOf = ({ endsOn, startsOn, stopped }: Item): Showing =>
    stopped || (endsOn && endsOn < demoDay(0))
      ? 'ended'
      : startsOn > demoDay(0)
        ? 'planned'
        : 'shown'
  const stateOf = (item: Item, locale: string): LanguageState => {
    const known = item.translations[locale]
    if (!known) return 'missing'
    if (!known.complete) return 'draft'
    return item.sourceRevision > known.sourceRevision ? 'outdated' : 'complete'
  }
  const statesOf = (item: Item) =>
    languages().map((locale, index) => ({
      locale,
      state: index
        ? stateOf(item, locale)
        : kind.isWritten(item)
          ? ('complete' as const)
          : ('draft' as const),
    }))
  const answerOf = (item: Item) => {
    const { textChangedAt: _, title, translations: _others, ...shown } = item
    return {
      ...shown,
      [kind.named ?? 'title']: title,
      languages: statesOf(item),
      showing: showingOf(item),
    }
  }
  const translationOf = (item: Item, locale: string) => {
    const known = item.translations[locale]
    const state = stateOf(item, locale)
    const { fields, title } = known ?? kind.begin(item)
    return {
      complete: known?.complete ?? false,
      fields,
      locale,
      revision: known?.revision ?? 0,
      sourceRevision: item.sourceRevision,
      state,
      textChangedAt: state === 'outdated' ? item.textChangedAt : null,
      title,
      updatedAt: known?.updatedAt ?? null,
      updatedBy: known?.updatedBy ?? null,
    }
  }

  const discard = (
    item: Item,
    deletedAt = daysAgo(0),
    deletedBy = DEMO_USER,
  ): DemoDeleted => ({
    deletedAt,
    deletedBy,
    id: item.id,
    kind: trashKind,
    name: item.title,
    restore: () => {
      items.push({
        ...item,
        stopped: { at: daysAgo(0), by: DEMO_USER, restored: true },
      })
    },
  })

  const change = (item: Item, body: Record<string, unknown>) => {
    const at = daysAgo(0)
    const written = {
      fields: (body.fields as Fields | undefined) ?? item.fields,
      title: String(body[kind.named ?? 'title'] ?? item.title).trim(),
    }
    const same = (a: unknown, b: unknown) =>
      JSON.stringify(a) === JSON.stringify(b)
    if (!same(source(written), source(item))) {
      item.sourceRevision += 1
      item.textChangedAt = at
    }
    if (!same([written.fields, written.title], [item.fields, item.title])) {
      item.contentEdit = next(item.contentEdit, at)
    }
    const own = kind.ownOf(body)
    const starts = body.startsOn as string | undefined
    const ends = body.endsOn as string | undefined
    if (
      starts !== undefined ||
      ends !== undefined ||
      Object.keys(own).length > 0
    ) {
      item.optionsEdit = next(item.optionsEdit, at)
    }
    const before = group(item)
    Object.assign(item, written, own, {
      endsOn: ends === undefined ? item.endsOn : ends || null,
      startsOn: starts === undefined ? item.startsOn : starts || demoDay(0),
      updatedAt: at,
      updatedBy: DEMO_USER,
    })
    if (group(item) !== before) {
      items = [item, ...items.filter((other) => other !== item)]
    }
  }

  const refused = (code: string, status = 409) => json({ code }, status)

  const answer = (
    { body, method, path, url }: DemoRequest,
    /** Of the list, and what its answer has besides. */
    {
      more = {},
      only = () => true,
    }: { more?: object; only?: (item: Item) => boolean } = {},
  ) => {
    const [id, action, locale] = path.split('/').slice(3)
    if (!id && method === 'GET') {
      const wanted = url.searchParams.get('showing')
      const found = items.filter(
        (item) => only(item) && (!wanted || showingOf(item) === wanted),
      )
      const { items: shown, page, pageSize } = pageOf(found, url, 20)
      return json({
        ...more,
        [collection]: shown.map(answerOf),
        page,
        pageSize,
        total: found.length,
      })
    }
    if (!id) {
      const item = make(
        `${collection}-${server.next()}`,
        String(body[kind.named ?? 'title']).trim(),
        [
          String(body.startsOn || demoDay(0)),
          String(body.endsOn || '') || null,
        ],
        body.fields as Fields,
        kind.ownOf(body) as Own,
      )
      item.updatedAt = daysAgo(0)
      items.unshift(item)
      return json(answerOf(item))
    }
    const item = items.find((one) => one.id === id)
    if (!item) {
      const gone = server.deleted.find((one) => one.id === id)
      if (!gone) return refused('NOT_FOUND', 404)
      const { deletedAt, deletedBy } = gone
      const restorable = server.keepsDeleted()
      return json({ code: 'DELETED', deletedAt, deletedBy, restorable }, 410)
    }
    if (action === 'translations') {
      if (method === 'PUT') {
        item.translations[locale] = {
          complete: body.complete === true,
          fields: body.fields as Fields,
          revision: (item.translations[locale]?.revision ?? 0) + 1,
          sourceRevision: Math.min(
            Number(body.sourceRevision ?? item.sourceRevision),
            item.sourceRevision,
          ),
          title: String(body.title ?? '').trim(),
          updatedAt: daysAgo(0),
          updatedBy: DEMO_USER,
        }
      }
      return json(translationOf(item, locale))
    }
    if (action === 'move') {
      const beside = items.filter((other) => group(other) === group(item))
      const other = beside[beside.indexOf(item) + (body.up ? -1 : 1)]
      return json({ moved: swap(items, item, other) })
    }
    if (action === 'stop') {
      if (showingOf(item) !== 'shown') return refused('NOT_SHOWN')
      item.stopped = { at: daysAgo(0), by: DEMO_USER, restored: false }
    } else if (action === 'show') {
      if (item.endsOn && item.endsOn < demoDay(0)) return refused('PERIOD_OVER')
      item.stopped = null
    } else if (method === 'PUT') change(item, body)
    else if (method === 'DELETE') {
      items = items.filter((other) => other !== item)
      server.deleted.unshift(discard(item))
      return json({ deletedId: id })
    }
    return json(answerOf(item))
  }

  const answers: Pick<
    DemoAnswers,
    'changeDefaultLanguage' | 'documents' | 'trashKinds'
  > = {
    changeDefaultLanguage: (from, to) => {
      for (const item of items) {
        const { [to]: written, ...others } = item.translations
        if (!written) continue
        const { fields, title } = item
        item.translations = {
          ...others,
          [from]: {
            ...written,
            complete: kind.isWritten(item),
            fields,
            sourceRevision: item.sourceRevision,
            title: kind.named ? '' : title,
          },
        }
        item.fields = written.fields
        if (!kind.named) item.title = written.title
      }
    },
    documents: () =>
      items.map((item) => ({
        collection,
        id: item.id,
        label: kind.label,
        languages: statesOf(item),
        source: JSON.stringify([item.fields, item.translations]),
        status: item.stopped ? 'draft' : 'published',
        texts: languages().flatMap((locale, index) => {
          const text = index ? item.translations[locale] : item
          return text
            ? [
                {
                  locale,
                  text: kind.words(text.fields).trim(),
                  title: kind.named ? item.title : text.title,
                },
              ]
            : []
        }),
        title: item.title,
        updatedAt: item.updatedAt,
      })),
    trashKinds: [
      {
        name: trashKind,
        restoredNote: kind.restoredNote,
        severalNote: kind.severalNote,
        title: kind.label,
      },
    ],
  }

  return {
    answer,
    answers,
    /** For the trash, before anyone has deleted something. */
    discard,
    fill: (first: Item[]) => {
      items = first
    },
    items: () => items,
    make,
    refused,
  }
}
