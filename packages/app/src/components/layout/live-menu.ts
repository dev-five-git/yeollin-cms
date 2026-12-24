'use client'

import { useQueries } from '@tanstack/react-query'

import { type Menu, withLinks } from '@/lib/menu'
import { parts } from '@/plugin-parts/menu'

const LIVE = Object.entries(parts).flatMap(([plugin, { live }]) =>
  live ? [{ live, plugin }] : [],
)

/** The menu with the links that plugins only know while the site runs. */
export function useLiveMenu(menu: Menu): Menu {
  const answers = useQueries({ queries: LIVE.map(({ live }) => live) })
  return LIVE.reduce((whole, { plugin }, index) => {
    const links = answers[index].data
    // Until then, and if they cannot be loaded, the page of the plugin is there.
    return links ? withLinks(whole, plugin, links) : whole
  }, menu)
}
