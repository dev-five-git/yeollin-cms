import type { LanguageState } from '@/lib/content'
import { isEmpty } from '@/lib/content-draft'
import type { ContentEdit } from '@/lib/content-edit'

/** Codes, the default one first. */
type Languages = string[]

const ME = 'admin'
const ROOT = '/api/content/pages'
const IMAGE = 'media:11111111111111111111111111111111'

type Fields = Record<string, unknown>

interface DemoTranslation {
  complete: boolean
  fields: Fields
  revision: number
  sourceRevision: number
  title: string
  updatedAt: string
  updatedBy: string
}

export interface DemoEntry {
  author: string
  collection: string
  contentEdit: ContentEdit
  createdAt: string
  fields: Fields
  firstPublishedAt: string | null
  firstPublishedBy: string | null
  id: string
  mediaChangedAt: string | null
  mediaEdit: ContentEdit
  mediaRevision: number
  oldSlugs: { slug: string; usedUntil: string }[]
  publishedAt: string | null
  slug: string
  slugEdit: ContentEdit
  status: 'draft' | 'published'
  textChangedAt: string | null
  textRevision: number
  title: string
  translations: Record<string, DemoTranslation>
  updatedAt: string
  updatedBy: string
}

interface Answer {
  body: unknown
  status?: number
}

const unedited = (): ContentEdit => ({
  editedAt: null,
  editedBy: null,
  revision: 0,
})

const edited = (edit: ContentEdit, at: string): ContentEdit => ({
  editedAt: at,
  editedBy: ME,
  revision: edit.revision + 1,
})

export const written = (
  excerpt: string,
  html: string,
  image = '',
  alt = '',
) => ({
  body: { html },
  excerpt,
  heroAlt: alt,
  heroImage: image || null,
})

export function newEntry(
  id: string,
  title: string,
  slug: string,
  fields: Fields,
  at: string,
): DemoEntry {
  return {
    author: ME,
    collection: 'pages',
    contentEdit: unedited(),
    createdAt: at,
    fields,
    firstPublishedAt: null,
    firstPublishedBy: null,
    id,
    mediaChangedAt: null,
    mediaEdit: unedited(),
    mediaRevision: 1,
    oldSlugs: [],
    publishedAt: null,
    slug,
    slugEdit: unedited(),
    status: 'draft',
    textChangedAt: null,
    textRevision: 1,
    title,
    translations: {},
    updatedAt: at,
    updatedBy: ME,
  }
}

/** One page for each state that the list and the editor can show. */
export function demoEntries(): DemoEntry[] {
  return [
    {
      ...newEntry(
        'page-about',
        '기관 소개',
        'about',
        written(
          '한빛문화재단이 하는 일을 소개합니다.',
          '<h2>함께 만드는 문화</h2><p>한빛문화재단은 <strong>누구나 문화를 누리는 지역</strong>을 만듭니다.</p><ul><li><p>전시와 공연</p></li><li><p>어린이 문화 교실</p></li><li><p>지역 예술인 지원</p></li></ul><blockquote><p>문화는 가까이 있을 때 힘이 됩니다.</p></blockquote>',
          IMAGE,
          '한빛문화재단 본관 전경',
        ),
        '2026-08-28T01:00:00.000Z',
      ),
      firstPublishedAt: '2026-08-29T02:00:00.000Z',
      firstPublishedBy: ME,
      oldSlugs: [{ slug: 'intro', usedUntil: '2026-08-30T05:00:00.000Z' }],
      publishedAt: '2026-08-29T02:00:00.000Z',
      status: 'published',
      textChangedAt: '2026-09-01T04:18:00.000Z',
      textRevision: 2,
      translations: {
        en: {
          complete: true,
          fields: written(
            'What the Hanbit Foundation does.',
            '<h2>Culture we make together</h2><p>The Hanbit Foundation brings <strong>culture to everyone</strong> in the region.</p>',
            IMAGE,
            'Main building of the Hanbit Foundation',
          ),
          revision: 1,
          sourceRevision: 1,
          title: 'About us',
          updatedAt: '2026-08-29T01:30:00.000Z',
          updatedBy: 'editor',
        },
      },
      updatedAt: '2026-09-01T04:18:00.000Z',
    },
    {
      ...newEntry(
        'page-visit',
        '오시는 길',
        'visit',
        written(
          '관람 시간과 교통편을 안내합니다.',
          '<h2>관람 시간</h2><table><tbody><tr><th><p>구분</p></th><th><p>시간</p></th></tr><tr><td><p>전시실</p></td><td><p>10:00~18:00</p></td></tr><tr><td><p>공연장</p></td><td><p>공연 1시간 전부터</p></td></tr></tbody></table><p>월요일은 쉽니다.</p>',
        ),
        '2026-08-29T06:00:00.000Z',
      ),
      firstPublishedAt: '2026-08-31T02:00:00.000Z',
      firstPublishedBy: 'editor',
      publishedAt: '2026-08-31T02:00:00.000Z',
      status: 'published',
      translations: {
        en: {
          complete: true,
          fields: written(
            'Opening hours and directions.',
            '<h2>Opening hours</h2><p>10:00 to 18:00. Closed on Mondays.</p>',
          ),
          revision: 1,
          sourceRevision: 1,
          title: 'Visit us',
          updatedAt: '2026-08-31T01:40:00.000Z',
          updatedBy: 'editor',
        },
      },
      updatedAt: '2026-08-31T02:00:00.000Z',
      updatedBy: 'editor',
    },
    newEntry(
      'page-careers',
      '채용 안내',
      'careers',
      written('함께 일할 분을 찾습니다.', '', IMAGE),
      '2026-08-30T08:15:00.000Z',
    ),
  ]
}

const sourceRevision = (entry: DemoEntry) =>
  Math.max(entry.textRevision, entry.mediaRevision)

const texts = ({ heroImage: _, ...others }: Fields) => others

function stateOf(title: string, fields: Fields): LanguageState {
  if (!title && Object.values(texts(fields)).every(isEmpty)) return 'missing'
  const lacksAlt = !isEmpty(fields.heroImage) && isEmpty(fields.heroAlt)
  return !title || isEmpty(fields.body) || lacksAlt ? 'draft' : 'complete'
}

function translationState(entry: DemoEntry, locale: string): LanguageState {
  const known = entry.translations[locale]
  if (!known) return 'missing'
  if (known.complete) {
    return sourceRevision(entry) > known.sourceRevision
      ? 'outdated'
      : 'complete'
  }
  return stateOf(known.title, known.fields) === 'missing' ? 'missing' : 'draft'
}

export function answerOf(entry: DemoEntry, languages: Languages) {
  const { translations: _, ...shown } = entry
  return {
    ...shown,
    languages: languages.map((locale, index) => ({
      locale,
      state:
        index === 0
          ? stateOf(entry.title, entry.fields)
          : translationState(entry, locale),
    })),
    sourceRevision: sourceRevision(entry),
  }
}

function translationOf(entry: DemoEntry, locale: string) {
  const known = entry.translations[locale]
  const state = translationState(entry, locale)
  const since = (revision: number, at: string | null) =>
    state === 'outdated' && revision > known.sourceRevision ? at : null
  return {
    complete: known?.complete ?? false,
    fields: {
      ...(known?.fields ?? written('', '')),
      heroImage: entry.fields.heroImage,
    },
    locale,
    mediaChangedAt: since(entry.mediaRevision, entry.mediaChangedAt),
    revision: known?.revision ?? 0,
    sourceRevision: sourceRevision(entry),
    state,
    textChangedAt: since(entry.textRevision, entry.textChangedAt),
    title: known?.title ?? '',
    updatedAt: known?.updatedAt ?? null,
    updatedBy: known?.updatedBy ?? null,
  }
}

function slugTaken(entries: DemoEntry[], slug: string, own?: DemoEntry) {
  const others = entries.filter((entry) => entry !== own)
  if (others.some((entry) => entry.slug === slug)) {
    return { body: { code: 'DUPLICATE_SLUG' }, status: 409 }
  }
  const usedBy = others.find((entry) =>
    entry.oldSlugs.some((old) => old.slug === slug),
  )?.title
  return usedBy
    ? { body: { code: 'OLD_SLUG', usedBy }, status: 409 }
    : undefined
}

/** Saves the default language by the rules of the server. */
function change(entry: DemoEntry, input: Record<string, unknown>, at: string) {
  const title = (input.title as string | undefined) ?? entry.title
  const sent = input.fields as Fields | undefined
  const fields =
    input.fieldsToSave === 'media'
      ? { ...entry.fields, heroImage: sent?.heroImage }
      : { ...entry.fields, ...sent }
  const next = sourceRevision(entry) + 1
  const imageChanged = fields.heroImage !== entry.fields.heroImage
  if (
    title !== entry.title ||
    JSON.stringify(texts(fields)) !== JSON.stringify(texts(entry.fields))
  ) {
    entry.contentEdit = edited(entry.contentEdit, at)
    // The description of the image is not something to translate again.
    const words = ({ heroAlt: _, ...others }: Fields) =>
      JSON.stringify(texts(others))
    if (title !== entry.title || words(fields) !== words(entry.fields)) {
      entry.textRevision = next
      entry.textChangedAt = at
    }
  }
  if (imageChanged) {
    entry.mediaEdit = edited(entry.mediaEdit, at)
    for (const translation of Object.values(entry.translations)) {
      translation.fields = { ...translation.fields, heroAlt: '' }
    }
    if (fields.heroImage) {
      entry.mediaRevision = next
      entry.mediaChangedAt = at
    }
  }
  const kept = input.oldSlugs as string[] | undefined
  if (kept) {
    entry.oldSlugs = entry.oldSlugs.filter((old) => kept.includes(old.slug))
  }
  const slug = (input.slug as string | undefined) ?? entry.slug
  if (slug !== entry.slug) {
    entry.oldSlugs = entry.oldSlugs.filter((old) => old.slug !== slug)
    if (input.rememberOldSlug) {
      entry.oldSlugs.push({ slug: entry.slug, usedUntil: at })
    }
  }
  if (slug !== entry.slug || kept) entry.slugEdit = edited(entry.slugEdit, at)
  Object.assign(entry, { fields, slug, title, updatedAt: at, updatedBy: ME })
}

function list(entries: DemoEntry[], url: URL, languages: Languages): Answer {
  const read = (name: string) => url.searchParams.get(name) ?? ''
  const direction = read('order') === 'asc' ? 1 : -1
  const sort = read('sort') === 'title' ? 'title' : 'updatedAt'
  const found = entries
    .map((entry) => answerOf(entry, languages))
    .filter((entry) => !read('status') || entry.status === read('status'))
    .filter((entry) =>
      `${entry.title}\n${entry.slug}`
        .toLowerCase()
        .includes(read('search').toLowerCase()),
    )
    .filter(
      ({ languages }) =>
        !read('incomplete') ||
        languages.some(
          ({ locale, state }) =>
            locale === read('incomplete') && state !== 'complete',
        ),
    )
    .toSorted((a, b) => direction * a[sort].localeCompare(b[sort]))
  const page = Math.max(1, Number(read('page') || 1))
  const pageSize = Math.max(1, Number(read('pageSize') || 20))
  return {
    body: {
      entries: found.slice((page - 1) * pageSize, page * pageSize),
      page,
      pageSize,
      total: found.length,
    },
  }
}

/** Answers for pages in the demo, or null for any other address. */
export function answerContent(
  entries: DemoEntry[],
  path: string,
  method: string,
  input: Record<string, unknown>,
  url: URL,
  nextId: () => string,
  languages: Languages,
): Answer | null {
  const at = new Date().toISOString()
  if (path === ROOT && method === 'GET') return list(entries, url, languages)
  if (path === ROOT && method === 'POST') {
    const slug = String(input.slug)
    const taken = slugTaken(entries, slug)
    if (taken) return taken
    const fields = input.fields as Fields
    const entry = newEntry(nextId(), String(input.title), slug, fields, at)
    entries.unshift(entry)
    return { body: answerOf(entry, languages), status: 201 }
  }

  const match = path.match(
    /^\/api\/content\/pages\/([^/]+)(?:\/(publish|unpublish|translations\/([a-z]+)))?$/,
  )
  if (!match) return null
  const [, id, action, locale] = match
  const entry = entries.find((item) => item.id === id)
  if (!entry)
    return { body: { error: 'Content entry not found.' }, status: 404 }

  if (locale) {
    if (method === 'PUT') {
      const revision = sourceRevision(entry)
      entry.translations[locale] = {
        complete: input.complete === true,
        fields: input.fields as Fields,
        revision: (entry.translations[locale]?.revision ?? 0) + 1,
        sourceRevision: Math.min(
          Number(input.sourceRevision ?? revision),
          revision,
        ),
        title: String(input.title),
        updatedAt: at,
        updatedBy: ME,
      }
      Object.assign(entry, { updatedAt: at, updatedBy: ME })
    }
    return { body: translationOf(entry, locale) }
  }
  if (action === 'publish') {
    entry.firstPublishedAt ??= at
    entry.firstPublishedBy ??= ME
    Object.assign(entry, { publishedAt: at, status: 'published' })
  } else if (action === 'unpublish') {
    Object.assign(entry, { publishedAt: null, status: 'draft' })
  } else if (method === 'PUT') {
    const taken =
      typeof input.slug === 'string' && slugTaken(entries, input.slug, entry)
    if (taken) return taken
    change(entry, input, at)
  } else if (method === 'DELETE') {
    entries.splice(entries.indexOf(entry), 1)
  }
  return { body: answerOf(entry, languages) }
}

/** Lets the texts of two languages change places, as the server does. */
export function changeDefault(entry: DemoEntry, from: string, to: string) {
  const { [to]: next, ...others } = entry.translations
  if (!next) return
  entry.translations = {
    ...others,
    [from]: {
      complete: stateOf(entry.title, entry.fields) === 'complete',
      fields: entry.fields,
      revision: entry.contentEdit.revision + next.revision + 1,
      sourceRevision: sourceRevision(entry),
      title: entry.title,
      updatedAt: entry.contentEdit.editedAt ?? entry.updatedAt,
      updatedBy: entry.contentEdit.editedBy ?? entry.updatedBy,
    },
  }
  entry.contentEdit = {
    editedAt: next.updatedAt,
    editedBy: next.updatedBy,
    revision: entry.contentEdit.revision + next.revision + 1,
  }
  entry.fields = { ...next.fields, heroImage: entry.fields.heroImage }
  entry.title = next.title
}
