import type { LanguageState } from './content'
import { isEmpty } from './content-draft'
import type { ContentEdit } from './content-edit'

/** Codes, the default one first. */
type Languages = string[]

const ME = 'admin'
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

export function newEntry(
  collection: string,
  id: string,
  title: string,
  slug: string,
  fields: Fields,
  at: string,
): DemoEntry {
  return {
    author: ME,
    collection,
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

const sourceRevision = (entry: DemoEntry) =>
  Math.max(entry.textRevision, entry.mediaRevision)

/** Fields as nobody has written them yet. */
const emptied = (fields: Fields): Fields =>
  Object.fromEntries(
    Object.entries(fields).map(([name, value]) => [
      name,
      typeof value === 'string' ? '' : value && { html: '' },
    ]),
  )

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

export function answerOf<Entry extends DemoEntry>(
  entry: Entry,
  languages: Languages,
) {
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
      ...(known?.fields ?? emptied(entry.fields)),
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

/** Answers for the entries below `root`, or null for any other address. */
export function answerContent(
  entries: DemoEntry[],
  root: string,
  path: string,
  method: string,
  input: Record<string, unknown>,
  url: URL,
  nextId: () => string,
  languages: Languages,
): Answer | null {
  const at = new Date().toISOString()
  if (path === root && method === 'GET') return list(entries, url, languages)
  if (path === root && method === 'POST') {
    const slug = String(input.slug)
    const taken = slugTaken(entries, slug)
    if (taken) return taken
    const fields = input.fields as Fields
    const entry = newEntry(
      root.split('/').at(-1) ?? '',
      nextId(),
      String(input.title),
      slug,
      fields,
      at,
    )
    entries.unshift(entry)
    return { body: answerOf(entry, languages), status: 201 }
  }

  if (!path.startsWith(`${root}/`)) return null
  const match = path
    .slice(root.length)
    .match(/^\/([^/]+)(?:\/(publish|unpublish|translations\/([a-z]+)))?$/)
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

/** The summary and the body without their formatting. */
export const wordsOf = (fields: Record<string, unknown>) => {
  const { html = '' } = (fields.body ?? {}) as { html?: string }
  return `${fields.excerpt ?? ''} ${html}`
    .replace(/<\/?(?:strong|em|u|a)\b[^>]*>/g, '')
    .replace(/<[^>]*>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}
