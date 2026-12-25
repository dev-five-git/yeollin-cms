import { changedNames, type Names } from '@/lib/names'

import type { Board, BoardChanges, BoardSwitches } from './api'

/** From the server, which takes the same files as the media library. */
export const MOST_MEGABYTES = 50

export interface CategoryDraft {
  /** Its ID, or a name for the time until it has one. */
  key: string
  names: Names
  posts: number
}

/** A board as someone is changing it. */
export interface BoardDraft extends BoardSwitches {
  attachmentMaxMb: string
  categories: CategoryDraft[]
  names: Names
  removedOldSlugs: string[]
  slug: string
}

export type SwitchName = keyof BoardSwitches

const SWITCHES: SwitchName[] = [
  'approvalEnabled',
  'attachmentsEnabled',
  'categoriesEnabled',
  'periodsEnabled',
  'pinningEnabled',
  'public',
]

/** What a new board starts with. Figma: 260:70779. */
const BLANK: BoardDraft = {
  approvalEnabled: false,
  attachmentMaxMb: '20',
  attachmentsEnabled: true,
  categories: [],
  categoriesEnabled: false,
  names: {},
  periodsEnabled: false,
  pinningEnabled: true,
  public: true,
  removedOldSlugs: [],
  slug: '',
}

export const draftOf = (board?: Board): BoardDraft =>
  board
    ? {
        ...(Object.fromEntries(
          SWITCHES.map((name) => [name, board[name]]),
        ) as unknown as BoardSwitches),
        attachmentMaxMb: String(board.attachmentMaxMb),
        categories: board.categories.map(({ id, names, posts = 0 }) => ({
          key: id,
          names,
          posts,
        })),
        names: board.names,
        removedOldSlugs: [],
        slug: board.slug,
      }
    : BLANK

/** What someone changed, in the form that the server takes. */
export function changesOf(draft: BoardDraft, board?: Board): BoardChanges {
  const before = draftOf(board)
  const changes: BoardChanges = {}

  const names = changedNames(before.names, draft.names)
  if (names) changes.names = names
  if (draft.slug !== before.slug) changes.slug = draft.slug
  for (const name of SWITCHES) {
    if (!board || draft[name] !== before[name]) changes[name] = draft[name]
  }
  // Nobody sees the number while attachments are off.
  if (
    draft.attachmentsEnabled &&
    (!board || draft.attachmentMaxMb !== before.attachmentMaxMb)
  ) {
    changes.attachmentMaxMb = Number(draft.attachmentMaxMb)
  }
  if (draft.removedOldSlugs.length > 0) {
    changes.removeOldSlugs = draft.removedOldSlugs
  }

  const keys = draft.categories.map(({ key }) => key)
  const kept = before.categories.filter(({ key }) => keys.includes(key))
  const added = draft.categories.filter(
    ({ key }) => !before.categories.some((category) => category.key === key),
  )
  const removed = before.categories.filter(({ key }) => !keys.includes(key))
  const renamed = kept.flatMap(({ key, names: old }) => {
    const now = draft.categories.find((category) => category.key === key)
    const different = now && changedNames(old, now.names)
    return different ? [[key, different] as const] : []
  })
  if (added.length > 0) {
    changes.addCategories = added.map(({ key, names: all }) => ({
      key,
      names: changedNames({}, all) ?? {},
    }))
  }
  if (removed.length > 0) {
    changes.removeCategories = removed.map(({ key }) => key)
  }
  if (renamed.length > 0) changes.renameCategories = Object.fromEntries(renamed)
  // Where the server would leave them without an order.
  const unmoved = [...kept, ...added].map(({ key }) => key)
  if (unmoved.join() !== keys.join()) changes.categoryOrder = keys
  return changes
}

/** New categories only have the keys that the screen gave them, until the board is there. */
export const withKeysOf = (draft: BoardDraft, board: Board): BoardDraft => ({
  ...draft,
  categories: draft.categories.map((category) => {
    const names = JSON.stringify(changedNames({}, category.names))
    const saved = board.categories.find(
      (one) =>
        one.id === category.key ||
        JSON.stringify(changedNames({}, one.names)) === names,
    )
    return saved ? { ...category, key: saved.id } : category
  }),
})

export const isSlug = (slug: string) => /^[a-z0-9]+(-[a-z0-9]+)*$/.test(slug)

export const isMegabytes = (value: string) =>
  /^\d+$/.test(value) && Number(value) >= 1 && Number(value) <= MOST_MEGABYTES
