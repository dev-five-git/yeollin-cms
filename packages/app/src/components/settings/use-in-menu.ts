import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { useWholeMenu } from '@/components/layout/menu-context'
import { linksBy } from '@/lib/menu'
import { hiddenMenusQuery, showInMenu } from '@/lib/plugins'

/** Whether a plugin shows in the menu, until the page is saved. */
export function useInMenu(plugin: string) {
  const client = useQueryClient()
  const links = linksBy(useWholeMenu(), plugin)
  const { data, error, refetch } = useQuery(hiddenMenusQuery)
  const [draft, setDraft] = useState<boolean>()

  const saved = data && !data.includes(plugin)
  const shown = draft ?? saved
  const changed = shown !== saved

  return {
    change: setDraft,
    changed,
    error: data ? null : error,
    /** Nothing to hide if it is empty. */
    links,
    plugin,
    refetch,
    save: async () => {
      if (!changed || shown === undefined) return
      client.setQueryData(
        hiddenMenusQuery.queryKey,
        await showInMenu(plugin, shown),
      )
      setDraft(undefined)
    },
    /** Left out until it is known. */
    shown,
  }
}

export type InMenu = ReturnType<typeof useInMenu>
