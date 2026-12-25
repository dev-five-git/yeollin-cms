/** Settings that are lists, each with the property that names its items. */
const SETTING_LISTS: Record<string, string> = {
  allowedAddresses: 'range',
  languages: 'code',
  shortcuts: 'id',
  widgets: 'id',
}

type Item = Record<string, unknown>

/** What someone did to a list, so that items others changed stay. */
interface ListChanges {
  order?: string[]
  remove?: string[]
  set?: Item[]
}

/** Settings that are different, for a `PATCH`. */
export type SettingChanges = Record<string, unknown>

/** Values must not change while someone edits them. Saving brings the latest. */
export const keptWhileEditing = {
  refetchOnReconnect: false,
  refetchOnWindowFocus: false,
}

/** The server may name the properties of an item in another order. */
const ordered = (_: string, value: unknown) =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(
        Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)),
      )
    : value

const same = (a: unknown, b: unknown) =>
  JSON.stringify(a, ordered) === JSON.stringify(b, ordered)

/** Settings that belong together, of which each can change by itself. */
const isGroup = (value: unknown): value is Item =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const byName = (items: unknown, id: string) =>
  new Map(((items ?? []) as Item[]).map((item) => [String(item[id]), item]))

/**
 * The settings that differ from those the page was opened with, for a `PATCH`.
 * Someone else may have saved the others in the meantime, and theirs stay.
 */
export function changedSettings<T extends object>(
  opened: T,
  now: Partial<T>,
): SettingChanges {
  const before = opened as Item
  return Object.fromEntries(
    Object.entries(now)
      .filter(([name, value]) => !same(before[name], value))
      .map(([name, value]) => {
        const id = SETTING_LISTS[name]
        const old = before[name]
        if (id) return [name, changedItems(old, value, id)]
        return [
          name,
          isGroup(old) && isGroup(value) ? changedSettings(old, value) : value,
        ]
      }),
  )
}

function changedItems(before: unknown, now: unknown, id: string): ListChanges {
  const old = byName(before, id)
  const items = byName(now, id)
  const names = [...items.keys()]
  const set = names
    .filter((name) => !same(old.get(name), items.get(name)))
    .map((name) => items.get(name) as Item)
  const remove = [...old.keys()].filter((name) => !items.has(name))
  // Where the items end up unless the server is told otherwise.
  const unmoved = [
    ...[...old.keys()].filter((name) => items.has(name)),
    ...names.filter((name) => !old.has(name)),
  ]
  return {
    ...(set.length > 0 && { set }),
    ...(remove.length > 0 && { remove }),
    ...(!same(names, unmoved) && { order: names }),
  }
}

/** What the server makes of the `stored` settings and a `PATCH` of them. */
export function withChanges<T extends object>(
  stored: T,
  changes: SettingChanges,
): T {
  const settings = { ...stored } as Item
  for (const [name, change] of Object.entries(changes)) {
    const id = SETTING_LISTS[name]
    if (!id || Array.isArray(change)) {
      const old = settings[name]
      settings[name] =
        isGroup(old) && isGroup(change) ? withChanges(old, change) : change
      continue
    }
    const { order = [], remove = [], set = [] } = change as ListChanges
    const items = byName(settings[name], id)
    for (const gone of remove) items.delete(gone)
    for (const item of set) items.set(String(item[id]), item)
    const place = (item: string) =>
      order.includes(item) ? order.indexOf(item) : order.length
    settings[name] = [...items]
      .sort(([a], [b]) => place(a) - place(b))
      .map(([, item]) => item)
  }
  return settings as T
}

/** Whether anything is different apart from what `changes` names. */
export function othersChanged<T extends object>(
  opened: T,
  saved: T,
  changes: SettingChanges,
): boolean {
  return Object.keys(opened).some((name) => {
    const before = (opened as Item)[name]
    const after = (saved as Item)[name]
    if (!(name in changes)) return !same(before, after)
    const id = SETTING_LISTS[name]
    if (!id) {
      const mine = changes[name]
      return (
        isGroup(before) &&
        isGroup(after) &&
        isGroup(mine) &&
        othersChanged(before, after, mine)
      )
    }
    const { order, remove = [], set = [] } = changes[name] as ListChanges
    const mine = new Set([...remove, ...set.map((item) => String(item[id]))])
    const rest = (items: unknown) => {
      const others = [...byName(items, id)].filter(([item]) => !mine.has(item))
      return order ? Object.fromEntries(others) : others
    }
    return !same(rest(before), rest(after))
  })
}

/** The server did not save them. `code` tells why, if it knows. */
export class SettingsError extends Error {
  constructor(
    readonly status: number,
    readonly code?: string,
  ) {
    super(`settings answered ${status}`)
  }
}

/**
 * Save what differs from the settings as they were `opened`. `others` tells that
 * someone else changed something else since, which the answer has as well.
 */
export async function saveSettings<T extends object>(
  path: string,
  opened: T,
  now: Partial<T>,
  /** Brings the answer into the form that `opened` has. */
  read = (answer: T) => answer,
): Promise<{ others: boolean; settings: T }> {
  const changes = changedSettings(opened, now)
  const response = await fetch(path, {
    body: JSON.stringify(changes),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })
  if (!response.ok) {
    const { code } = await response.json().catch(() => ({}))
    throw new SettingsError(response.status, code)
  }
  const settings = read(await response.json())
  return { others: othersChanged(opened, settings, changes), settings }
}
