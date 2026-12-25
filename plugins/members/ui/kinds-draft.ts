import type { KindSetting } from './settings-api'

/** A kind as the page shows it. New ones have a made-up ID until they are saved. */
export interface KindDraft extends KindSetting {
  isNew: boolean
}

/** What someone did with the kinds, so that the changes of others stay. */
export interface KindEdits {
  added: { id: string; name: string; slug: string }[]
  /** ID of the new default. */
  chosen?: string
  deleted: string[]
  /** New names by ID. */
  names: Record<string, string>
  /** IDs in their new order, if anything moved. */
  order?: string[]
}

export const NO_EDITS: KindEdits = { added: [], deleted: [], names: {} }

export const hasEdits = ({ added, chosen, deleted, names, order }: KindEdits) =>
  added.length > 0 ||
  deleted.length > 0 ||
  Object.keys(names).length > 0 ||
  chosen !== undefined ||
  order !== undefined

/** The kinds as they will be. */
export function kindsAfter(
  kinds: KindSetting[],
  edits: KindEdits,
): KindDraft[] {
  const { added, chosen, deleted, names, order } = edits
  const all: KindDraft[] = [
    ...kinds
      .filter(({ id }) => !deleted.includes(id))
      .map((kind) => ({
        ...kind,
        isNew: false,
        name: names[kind.id] ?? kind.name,
      })),
    ...added.map((kind) => ({
      ...kind,
      inUse: false,
      isDefault: false,
      isNew: true,
      members: 0,
    })),
  ]
  const owner = all.some(({ id }) => id === chosen) ? chosen : undefined
  const place = (id: string) => {
    const index = order?.indexOf(id) ?? -1
    return index < 0 ? all.length : index
  }
  return all
    .map((kind) => (owner ? { ...kind, isDefault: kind.id === owner } : kind))
    .sort((a, b) => place(a.id) - place(b.id))
}

/** What to send, with only what is different. */
export function kindChanges(kinds: KindSetting[], edits: KindEdits) {
  const all = kindsAfter(kinds, edits)
  const old = (id: string) => kinds.find((kind) => kind.id === id)
  const stayed = kinds.filter(({ id }) => !edits.deleted.includes(id))
  const usual = [...stayed, ...edits.added].map(({ id }) => id)
  const ordered = all.some(({ id }, index) => id !== usual[index])
  const inputs = all.flatMap(({ id, isDefault, isNew, name, slug }) => {
    const before = old(id)
    const input = {
      ...(isNew ? { name, slug } : { id }),
      ...(before && before.name !== name && { name }),
      ...(isDefault && !before?.isDefault && { isDefault }),
    }
    // Others only tell where they are.
    return ordered || Object.keys(input).length > 1 ? [input] : []
  })
  return {
    deleted: edits.deleted.filter((id) => old(id)),
    kinds: inputs,
    ordered,
  }
}
