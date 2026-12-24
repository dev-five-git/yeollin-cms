import type { ContentEntry } from './content'
import { ImagePicker } from './images'
import { isRichText, type RichText } from './rich-text'

/** What a person writes in one language. */
export interface Draft {
  fields: Record<string, unknown>
  title: string
}

/** The parts of a collection that have a place of their own on the screen. */
export interface FieldRoles {
  /** Describes the image in every language. */
  alt?: string
  /** Shared by every language. */
  image?: string
  rich: string[]
}

export const same = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b)

export function rolesOf(defaultValue: Record<string, unknown>): FieldRoles {
  const names = Object.keys(defaultValue)
  const image = names.find(
    (name) => /image$/i.test(name) && defaultValue[name] === null,
  )
  const alt = image?.replace(/image$/i, 'Alt')
  return {
    alt: alt && names.includes(alt) ? alt : undefined,
    image,
    rich: names.filter((name) => isRichText(defaultValue[name])),
  }
}

/** Visitors do not get to see images that no plugin serves. */
const VISIBLE = ImagePicker ? /<(img|table)\b/ : /<table\b/

export function isEmpty(value: unknown) {
  if (value === null || value === undefined) return true
  if (typeof value === 'string') return !value.trim()
  if (!isRichText(value)) return false
  const { html }: RichText = value
  return (
    !VISIBLE.test(html) &&
    !html
      .replace(/<[^>]*>/g, '')
      .replaceAll('&nbsp;', ' ')
      .trim()
  )
}

/** Names of the texts that a public page cannot lack. */
export function missingIn(draft: Draft, roles: FieldRoles) {
  const missing = roles.rich.filter((name) => isEmpty(draft.fields[name]))
  if (isEmpty(draft.title)) missing.unshift('title')
  if (
    roles.image &&
    roles.alt &&
    !isEmpty(draft.fields[roles.image]) &&
    isEmpty(draft.fields[roles.alt])
  ) {
    missing.push(roles.alt)
  }
  return missing
}

/** Only what the person changed, so that the rest cannot undo other edits. */
export function changesOf(
  draft: Draft,
  opened: ContentEntry,
  { image }: FieldRoles,
) {
  const changed = Object.keys(draft.fields).filter(
    (name) => !same(draft.fields[name], opened.fields[name]),
  )
  const onlyImage = changed.length === 1 && changed[0] === image
  return {
    ...(draft.title !== opened.title && { title: draft.title }),
    ...(changed.length > 0 && {
      fields: draft.fields,
      fieldsToSave: onlyImage
        ? 'media'
        : image && changed.includes(image)
          ? 'all'
          : 'content',
    }),
  }
}

/** The rules of the server, to answer before anything is sent. */
export const isSlug = (slug: string) => /^[a-z0-9]+(-[a-z0-9]+)*$/.test(slug)
