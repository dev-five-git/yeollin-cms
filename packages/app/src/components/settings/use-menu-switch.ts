import { useQueryClient } from '@tanstack/react-query'

import { hiddenMenusQuery, showInMenu } from '@/lib/plugins'
import { showToast } from '@/lib/toast'

import { type InMenu, useInMenu } from './use-in-menu'

/** Shows a plugin in the menu or hides it at once, where a page has nothing to save. */
export function useMenuSwitch(plugin: string, failure: string): InMenu {
  const client = useQueryClient()
  const key = hiddenMenusQuery.queryKey

  const change = async (shown: boolean) => {
    const before = client.getQueryData(key)
    const rest = (before ?? []).filter((name) => name !== plugin)
    client.setQueryData(key, shown ? rest : [...rest, plugin])
    try {
      client.setQueryData(key, await showInMenu(plugin, shown))
    } catch {
      client.setQueryData(key, before)
      showToast(failure, 'error')
    }
  }

  return {
    ...useInMenu(plugin),
    change: (shown) => void change(shown === true),
  }
}
