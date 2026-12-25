import type { Locale } from './locale'
import type { Names } from './names'
import type {
  DemoDocument,
  DemoMail,
  DemoRecord,
  DemoShortcut,
  DemoWidget,
  People,
} from './plugin-parts'

/** Codes of the languages of the site, the default one first. */
export function languagesOf({ settings }: DemoServer): string[] {
  const { defaultLocale, languages = [] } = (settings.site ?? {}) as {
    defaultLocale?: string
    languages?: { code: string }[]
  }
  return [
    ...new Set([defaultLocale ?? 'ko', ...languages.map(({ code }) => code)]),
  ]
}

/** Whether the server refuses `names`, as the site does not have their language. */
export const hasForeign = (server: DemoServer, names: Names = {}) =>
  Object.keys(names).some((code) => !languagesOf(server).includes(code))

export interface TrashKind {
  name: string
  /** What to tell when one is back, with {name} for its name. */
  restoredNote?: Record<Locale, string> | null
  /** What to add when some are back together with other items. */
  severalNote?: Record<Locale, string> | null
  /** What to tell when something else has its slug, with {slug} for it. */
  slugNote?: Record<Locale, string> | null
  title: Record<Locale, string>
}

export interface DemoTrashKind extends TrashKind {
  /**
   * What else is gone with `items` of this kind when `all` are deleted for good. Both
   * are IDs.
   */
  losses?: (items: string[], all: string[]) => Record<Locale, string> | null
}

/** Why something cannot come back now. */
export interface TrashBlock {
  /** Another item that has to come back before, and what to call restoring it. */
  first: { id: string; label: Record<Locale, string> } | null
  note: Record<Locale, string>
  /** What is in the way, and what to call going there. */
  open?: { href: string; label: Record<Locale, string> }
  title: Record<Locale, string>
}

/** Something that was deleted in the demo and can come back. */
export interface DemoDeleted {
  deletedAt: string
  /** Username. */
  deletedBy: string
  id: string
  kind: string
  name: string
  /**
   * Puts it back, under another slug if one is given. Answers with the slug that is
   * in use, or what is missing, if it cannot.
   */
  restore: (
    slug?: string,
  ) => TrashBlock | { slug: string; suggestion: string } | undefined
  /** Of its file. */
  sizeBytes?: number
}

/** Personal data that goes together on one day. */
export interface DemoUpcoming {
  id: string
  items: number
  name: Record<Locale, string>
  on: string
  /** To erase only what the line stands for. */
  until: number | null
  /** What to know before someone erases it. */
  warning: Record<Locale, string>
}

/** One kind of personal data that goes once its period is over. */
export interface DemoDisposalKind {
  /** Right beside a period, such as "after leaving". */
  after: Record<Locale, string>
  /** What to call it if the data goes at once. Null if it can stay without an end. */
  atOnce: Record<Locale, string> | null
  /** What to say to someone who turns the period off. */
  endless: Record<Locale, string> | null
  /** Answers how much is gone. */
  erase: (id: string, until: number | null) => number
  /** Data with a period of its own. */
  exceptions?: {
    count: (months: number | null) => number
    counted: Record<Locale, string>
    note: Record<Locale, string>
  }
  /** What another period would change. */
  foresee: (months: number | null) => { overdue: number; planned: number }
  from: Record<Locale, string>
  /** What to say of data that keeps the period of the day on which it came in. */
  intake?: Record<
    | 'changed'
    | 'changedNote'
    | 'first'
    | 'firstNote'
    | 'firstOverdue'
    | 'off',
    Record<Locale, string>
  >
  list: () => DemoUpcoming[]
  /** For how long it stays. 0 is at once, and null until someone erases it. */
  months: number | null
  name: string
  /** Gives a day to what has none. */
  schedule: () => void
  title: Record<Locale, string>
}

/** Personal data that is gone. */
export interface DemoDisposed {
  /** Username. */
  actor: string | null
  at: string
  byItself: boolean
  detail: string | null
  items: number
  kind: string
  reason: string
  title: Record<Locale, string>
}

/** What the plugins of the demo know of each other. */
export interface DemoServer {
  changeDefaultLanguage: (from: string, to: string) => void
  /** What was deleted, for a plugin that brings it back. */
  deleted: DemoDeleted[]
  /** Personal data of the plugins of the build that goes one day. */
  disposalKinds: () => DemoDisposalKind[]
  /** What is gone of it, newest first. */
  disposed: DemoDisposed[]
  documents: () => DemoDocument[]
  /** What the plugins of the build send by mail. */
  mails: () => DemoMail[]
  /** Whether a plugin of the build brings back what people delete. */
  keepsDeleted: () => boolean
  /** Those of every plugin that follow the default language. */
  names: () => Names[]
  /** A number that no other item has. */
  next: () => number
  people: () => People
  /** Of every plugin, newest first. */
  records: () => DemoRecord[]
  /** By plugin. */
  settings: Record<string, Record<string, unknown>>
  shortcutHelp: () => Record<Locale, string>[]
  shortcuts: () => DemoShortcut[]
  /** What the plugins of the build put into the trash. */
  trashKinds: () => DemoTrashKind[]
  widgets: () => (DemoWidget & { plugin: string })[]
}

/** The account that everyone uses who tries the demo. */
export const DEMO_USER = 'admin'
/** Everyone who tries the demo is at this address. */
export const DEMO_ADDRESS = '203.0.113.24'
/** When most of what is in the demo was last changed. */
export const DEMO_NOW = '2026-09-01T04:30:00.000Z'

export const DAY = 86_400_000
export const daysAgo = (days: number) =>
  new Date(Date.now() - days * DAY).toISOString()

export const json = (value: unknown, status = 200) =>
  new Response(JSON.stringify(value), {
    headers: { 'Content-Type': 'application/json' },
    status,
  })

export function pageOf<T>(items: T[], url: URL, defaultPageSize: number) {
  const page = Math.max(1, Number(url.searchParams.get('page') ?? 1))
  const pageSize = Math.max(
    1,
    Number(url.searchParams.get('pageSize') ?? defaultPageSize),
  )
  const start = (page - 1) * pageSize
  return { items: items.slice(start, start + pageSize), page, pageSize }
}
