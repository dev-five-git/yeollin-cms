import { type DemoEntry, newEntry, written } from './mock-content'
import type { TrashItem } from './trash'

type Media = Record<string, unknown>

/** What was deleted, with what it takes to put it back. */
export type DemoTrash = Omit<TrashItem, 'expiresAt'> &
  ({ entry: DemoEntry } | { media: Media })

interface Shelves {
  contentEntries: DemoEntry[]
  media: Media[]
  trash: DemoTrash[]
}

const DAY = 86_400_000
const PAGES = 'content.pages'
const KINDS = [
  { name: PAGES, title: { en: 'Pages', ko: '페이지' } },
  { name: 'media', title: { en: 'Media', ko: '미디어' } },
]

const ago = (days: number) => new Date(Date.now() - days * DAY).toISOString()

/** One item for each badge, and one whose slug is taken. */
export function demoTrash(): DemoTrash[] {
  const page = (
    id: string,
    name: string,
    slug: string,
    days: number,
    deletedBy: string,
  ): DemoTrash => ({
    deletedAt: ago(days),
    deletedBy,
    entry: newEntry(
      id,
      name,
      slug,
      written('', `<p>${name}</p>`),
      ago(days + 60),
    ),
    id,
    kind: PAGES,
    name,
  })
  const image = (digit: string, name: string, days: number): DemoTrash => {
    const id = digit.repeat(32)
    return {
      deletedAt: ago(days),
      deletedBy: 'editor',
      id,
      kind: 'media',
      media: {
        altText: '',
        createdAt: ago(days + 60),
        id,
        mimeType: 'image/png',
        originalName: name,
        reference: `media:${id}`,
        sizeBytes: 482_000,
        uploadedBy: 'editor',
        url: `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 3 2"><rect width="3" height="2" fill="#94a3b8"/></svg>')}`,
      },
      name,
    }
  }
  return [
    page('trash-careers', '채용 안내 (2025)', 'careers-2025', 1, 'admin'),
    image('a', '행사 포스터 시안.png', 3),
    page('trash-event', '이벤트 안내 (초안)', 'event', 16, 'seojun'),
    // Another page of the demo has this slug.
    page('trash-visit', '구 오시는 길', 'visit', 26, 'admin'),
    image('b', '옛 로고.png', 28),
  ]
}

export const discardedEntry = (entry: DemoEntry): DemoTrash => ({
  deletedAt: ago(0),
  deletedBy: 'admin',
  entry,
  id: entry.id,
  kind: PAGES,
  name: entry.title,
})

export const discardedMedia = (media: Media): DemoTrash => ({
  deletedAt: ago(0),
  deletedBy: 'admin',
  id: String(media.id),
  kind: 'media',
  media,
  name: String(media.originalName),
})

export function answerTrash(
  state: Shelves,
  path: string,
  method: string,
  url: URL,
  body: Record<string, unknown>,
) {
  if (path === '/api/trash' && method === 'GET') return list(state.trash, url)
  if (method !== 'POST') return null
  const ids = (body.ids ?? []) as string[]
  const chosen = state.trash.filter(({ id }) => ids.includes(id))
  const drop = (item: DemoTrash) =>
    state.trash.splice(state.trash.indexOf(item), 1)

  if (path === '/api/trash/purge') {
    chosen.forEach(drop)
    return { purged: chosen.length }
  }
  if (path !== '/api/trash/restore') return null
  const restored: string[] = []
  const taken = []
  for (const item of chosen) {
    if ('media' in item) {
      state.media.unshift(item.media)
    } else {
      const { entry, id, name } = item
      const inUse = (slug: string) =>
        state.contentEntries.some(
          (other) =>
            other.slug === slug ||
            other.oldSlugs.some((old) => old.slug === slug),
        )
      const slug = String(body.slug ?? entry.slug)
      if (inUse(slug)) {
        let number = 2
        while (inUse(`${entry.slug}-${number}`)) number += 1
        taken.push({ id, name, slug, suggestion: `${entry.slug}-${number}` })
        continue
      }
      state.contentEntries.unshift({
        ...entry,
        publishedAt: null,
        slug,
        status: 'draft',
        updatedAt: ago(0),
        updatedBy: 'admin',
      })
    }
    drop(item)
    restored.push(item.id)
  }
  return { restored, taken }
}

function list(trash: DemoTrash[], url: URL) {
  const read = (name: string) => url.searchParams.get(name) ?? ''
  const later = read('order') === 'asc' ? 1 : -1
  const found = trash
    .filter(
      ({ kind, name }) =>
        (!read('kind') || kind === read('kind')) &&
        name.toLowerCase().includes(read('search').toLowerCase()),
    )
    .sort((a, b) => later * (a.deletedAt < b.deletedAt ? -1 : 1))
  const page = Number(read('page')) || 1
  const pageSize = Number(read('pageSize')) || 20
  return {
    items: found
      .slice((page - 1) * pageSize, page * pageSize)
      .map(({ deletedAt, deletedBy, id, kind, name }) => ({
        deletedAt,
        deletedBy,
        expiresAt: new Date(Date.parse(deletedAt) + 30 * DAY).toISOString(),
        id,
        kind,
        name,
      })),
    kinds: KINDS,
    page,
    pageSize,
    total: found.length,
  }
}
