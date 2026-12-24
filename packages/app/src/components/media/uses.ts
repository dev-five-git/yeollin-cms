import type { Locale } from '@/lib/locale'
import type { MediaUse } from '@/lib/media'
import type { Menu, MenuLabel } from '@/lib/menu'

import type { MediaText } from './media-text'

export type CollectionLabels = Record<string, MenuLabel>

/** What the menu calls the collections, by the last part of their address. */
export const collectionLabels = (menu: Menu): CollectionLabels =>
  Object.fromEntries(
    [...menu.main, ...menu.settings, ...menu.pinned]
      .flatMap(({ links }) => links)
      .map(({ label, path }) => [path.split('/').at(-1), label]),
  )

/** Sums up where a file is used: 페이지 2곳. */
export function summarize(
  uses: MediaUse[],
  labels: CollectionLabels,
  locale: Locale,
  text: MediaText,
) {
  const nameOf = (collection: string) =>
    labels[collection]?.[locale] ?? collection
  const counts = new Map<string, number>()
  for (const { collection } of uses)
    counts.set(collection, (counts.get(collection) ?? 0) + 1)
  const names = [...counts.keys()].map(nameOf)
  return {
    nameOf,
    /** The collection, if there is only one. */
    only: names.length === 1 ? names[0] : undefined,
    summary: [...counts]
      .map(([collection, count]) => text.use(nameOf(collection), count))
      .join(', '),
  }
}
