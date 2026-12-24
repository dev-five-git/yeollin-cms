import type { Locale } from './locale'
import type {
  DemoDocument,
  DemoRecord,
  DemoWidget,
  People,
} from './plugin-parts'

export interface TrashKind {
  name: string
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
   * in use if it cannot.
   */
  restore: (slug?: string) => { slug: string; suggestion: string } | undefined
  /** Of its file. */
  sizeBytes?: number
}

/** What the plugins of the demo know of each other. */
export interface DemoServer {
  changeDefaultLanguage: (from: string, to: string) => void
  /** What was deleted, for a plugin that brings it back. */
  deleted: DemoDeleted[]
  documents: () => DemoDocument[]
  /** Whether a plugin of the build brings back what people delete. */
  keepsDeleted: () => boolean
  /** A number that no other item has. */
  next: () => number
  people: () => People
  /** Of every plugin, newest first. */
  records: () => DemoRecord[]
  /** By plugin. */
  settings: Record<string, Record<string, unknown>>
  /** What the plugins of the build put into the trash. */
  trashKinds: () => TrashKind[]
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
