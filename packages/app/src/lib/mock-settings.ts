import { type ListChanges, SETTING_LISTS } from './settings'

type Item = Record<string, unknown>

/** What the server does with a `PATCH` of settings. */
export function mergeSettings<T extends object>(stored: T, changes: Item): T {
  const settings = { ...stored } as Item
  for (const [name, change] of Object.entries(changes)) {
    const id = SETTING_LISTS[name]
    settings[name] =
      id && !Array.isArray(change)
        ? mergeItems(
            (settings[name] ?? []) as Item[],
            change as ListChanges,
            id,
          )
        : change
  }
  return settings as T
}

function mergeItems(
  stored: Item[],
  { order = [], remove = [], set = [] }: ListChanges,
  id: string,
) {
  const items = new Map(stored.map((item) => [String(item[id]), item]))
  for (const name of remove) items.delete(name)
  for (const item of set) items.set(String(item[id]), item)
  const place = (name: string) =>
    order.includes(name) ? order.indexOf(name) : order.length
  return [...items]
    .sort(([a], [b]) => place(a) - place(b))
    .map(([, item]) => item)
}
