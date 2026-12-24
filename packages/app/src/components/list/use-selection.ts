import { useState } from 'react'

export type Selection<T> = ReturnType<typeof useSelection<T & { id: string }>>

/** Entries that people choose on a page of a list, to do the same to all of them. */
export function useSelection<T extends { id: string }>(
  entries: T[],
  refetch: () => Promise<unknown>,
) {
  const [selected, setSelected] = useState<string[]>([])
  const [busy, setBusy] = useState(false)

  /** Sends one request per entry and tells which ones went wrong. */
  const each = async (targets: T[], send: (id: string) => Promise<unknown>) => {
    setBusy(true)
    const failures: { cause: unknown; id: string }[] = []
    for (const { id } of targets) {
      try {
        await send(id)
      } catch (cause) {
        failures.push({ cause, id })
      }
    }
    setSelected(failures.map(({ id }) => id))
    await refetch()
    setBusy(false)
    return failures
  }

  return {
    busy,
    // Only what is on the page can be selected.
    chosen: entries.filter(({ id }) => selected.includes(id)),
    clear: () => setSelected([]),
    each,
    has: (id: string) => selected.includes(id),
    toggle: (ids: string[], on: boolean) =>
      setSelected((current) =>
        on
          ? [...new Set([...current, ...ids])]
          : current.filter((id) => !ids.includes(id)),
      ),
  }
}
