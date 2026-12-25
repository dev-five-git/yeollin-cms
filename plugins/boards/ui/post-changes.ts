import { nativeName } from '@/lib/content-edit'
import { fileSize } from '@/lib/file-size'
import type { Locale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { plainText, type RichText } from '@/lib/rich-text'

import { type Board } from './api'
import type { Attachment, PostChanges, PostVersion } from './posts-api'
import type { PostsText } from './posts-text'
import type { ReviewText } from './review-text'
import { localTime } from './site-time'

export interface Change {
  after: string
  before: string
  /** The values are references to images. */
  image?: boolean
  label: string
  /** What the values do not tell. */
  note?: string
}

/** Longest common lines of two texts, as pairs of their places. */
function commonLines(before: string[], after: string[]) {
  const lengths = [...before, ''].map(() => after.map(() => 0).concat(0))
  for (let i = before.length - 1; i >= 0; i -= 1) {
    for (let j = after.length - 1; j >= 0; j -= 1) {
      lengths[i][j] =
        before[i] === after[j]
          ? lengths[i + 1][j + 1] + 1
          : Math.max(lengths[i + 1][j], lengths[i][j + 1])
    }
  }
  const pairs: [number, number][] = []
  let [i, j] = [0, 0]
  while (i < before.length && j < after.length) {
    if (before[i] === after[j]) {
      pairs.push([i, j])
      i += 1
      j += 1
    } else if (lengths[i + 1][j] >= lengths[i][j + 1]) i += 1
    else j += 1
  }
  return pairs
}

/** The lines that are not in the other text. Dots stand for those between them. */
function onlyIn(lines: string[], common: Set<number>) {
  const shown: string[] = []
  lines.forEach((line, index) => {
    if (common.has(index)) return
    if (shown.length > 0 && common.has(index - 1)) shown.push('…')
    shown.push(line)
  })
  return shown.join('\n')
}

/** What differs between two texts, without the lines that are the same. */
export function changedLines(before: string, after: string) {
  const lines = (text: string) =>
    text.split(/\n+/).filter((line) => line.trim())
  const [old, next] = [lines(before), lines(after)]
  const pairs = commonLines(old, next)
  return {
    after: onlyIn(next, new Set(pairs.map(([, index]) => index))),
    before: onlyIn(old, new Set(pairs.map(([index]) => index))),
  }
}

/** Every field that an approval would change, in the order of the editor. */
export function changesOf(
  { after, before }: PostChanges,
  board: Board,
  {
    compare,
    locale,
    owner,
    text,
    timeZone,
  }: {
    compare: ReviewText['compare']
    locale: Locale
    /** Code of the default language. */
    owner: string
    text: PostsText
    timeZone: string
  },
): Change[] {
  const found: Change[] = []
  const add = (
    label: string,
    values: [string, string],
    more?: Partial<Change>,
  ) => {
    if (values[0] === values[1] && !more?.note) return
    found.push({ after: values[1], before: values[0], label, ...more })
  }
  const labels = text.fields
  const own = (label: string, locale: string) =>
    locale === owner ? label : `${nativeName(locale)} ${label}`

  for (const next of after.texts) {
    const old = before.texts.find(({ locale }) => locale === next.locale)
    const name = (label: string) => own(label, next.locale)
    const bodies = [old?.fields.body, next.fields.body].map((body) =>
      body ? plainText(body as RichText) : '',
    )
    add(name(labels.title), [old?.title ?? '', next.title])
    if ((old?.fields.body?.html ?? '') !== next.fields.body.html) {
      const sameWords = bodies[0] === bodies[1]
      const lines = changedLines(bodies[0], bodies[1])
      if (sameWords) {
        add(name(labels.body), [bodies[0], bodies[1]], {
          note: compare.formatOnly,
        })
      } else add(name(labels.body), [lines.before, lines.after])
    }
  }
  const categoryOf = ({ categoryId }: PostVersion) => {
    const category = board.categories.find(({ id }) => id === categoryId)
    return category ? nameOf(category.names, locale, owner) : text.noCategory
  }
  if (board.categoriesEnabled) {
    add(text.category, [categoryOf(before), categoryOf(after)])
  }
  const filesOf = (files: Attachment[]) =>
    files
      .map(({ name, sizeBytes }) => `${name} · ${fileSize(sizeBytes)}`)
      .join('\n')
  const idsOf = (files: Attachment[]) => files.map(({ id }) => id).join()
  if (idsOf(before.attachments) !== idsOf(after.attachments)) {
    const values = [
      filesOf(before.attachments),
      filesOf(after.attachments),
    ] as [string, string]
    add(
      text.attachments.title,
      values,
      values[0] === values[1] ? { note: compare.otherFile } : undefined,
    )
  }
  const [oldImage, nextImage] = [before, after].map(
    ({ texts }) => texts[0]?.fields.heroImage ?? '',
  )
  add(labels.image, [oldImage, nextImage], { image: true })
  for (const next of after.texts) {
    const old = before.texts.find(({ locale }) => locale === next.locale)
    add(own(labels.alt, next.locale), [
      old?.fields.heroAlt ?? '',
      next.fields.heroAlt ?? '',
    ])
  }
  for (const next of after.texts.slice(1)) {
    const old = before.texts.find(({ locale }) => locale === next.locale)
    const done = (complete = false) =>
      complete ? compare.done : compare.undone
    add(compare.complete(nativeName(next.locale)), [
      done(old?.complete),
      done(next.complete),
    ])
  }
  if (board.pinningEnabled) {
    const pinned = (version: PostVersion) =>
      version.pinned ? text.pinned : text.notPinned
    add(text.pinning, [pinned(before), pinned(after)])
  }
  const start = ({ publishAt }: PostVersion) =>
    publishAt ? text.plannedFor(localTime(publishAt, timeZone)) : text.atOnce
  add(text.method, [start(before), start(after)])
  const end = ({ endsOn }: PostVersion) =>
    endsOn ? compare.until(endsOn) : text.stays
  add(text.period, [end(before), end(after)])
  return found
}
