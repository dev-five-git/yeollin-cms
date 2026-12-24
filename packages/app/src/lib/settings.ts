/** Settings that are lists, each with the property that names its items. */
export const SETTING_LISTS: Record<string, string> = {
  allowedAddresses: 'range',
  languages: 'code',
  shortcuts: 'id',
  widgets: 'id',
}

type Item = Record<string, unknown>

/** What someone did to a list, so that items others changed stay. */
export interface ListChanges {
  order?: string[]
  remove?: string[]
  set?: Item[]
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/**
 * The settings that differ from those the page was opened with, for a `PATCH`.
 * Someone else may have saved the others in the meantime, and theirs stay.
 */
export function changedSettings<T extends object>(
  opened: T,
  now: Partial<T>,
): Record<string, unknown> {
  const before = opened as Item
  return Object.fromEntries(
    Object.entries(now).flatMap(([name, value]) => {
      if (same(before[name], value)) return []
      const id = SETTING_LISTS[name]
      if (!id) return [[name, value]]
      const changes = changedItems(before[name] as Item[], value as Item[], id)
      return Object.keys(changes).length > 0 ? [[name, changes]] : []
    }),
  )
}

function changedItems(before: Item[], now: Item[], id: string): ListChanges {
  const name = (item: Item) => String(item[id])
  const old = new Map(before.map((item) => [name(item), item]))
  const names = now.map(name)
  const set = now.filter((item) => {
    const other = old.get(name(item))
    return !other || Object.keys(item).some((key) => item[key] !== other[key])
  })
  const remove = [...old.keys()].filter((other) => !names.includes(other))
  // Where the items end up unless the server is told otherwise.
  const unmoved = [
    ...[...old.keys()].filter((other) => names.includes(other)),
    ...names.filter((other) => !old.has(other)),
  ]
  return {
    ...(set.length > 0 && { set }),
    ...(remove.length > 0 && { remove }),
    ...(!same(names, unmoved) && { order: names }),
  }
}
