'use client'

import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { useLocale } from '@/lib/locale'
import { siteQuery, useBrand } from '@/lib/site'
import { drawTabIcons, type TabIcon } from '@/lib/tab-icon'

/** The icon of the tab, and of the home screen of phones. */
export function TabIcons() {
  const { mark } = useBrand(useLocale())
  // Not with a letter that changes as soon as the name of the site is there.
  const { isPending } = useQuery(siteQuery)
  const [icons, setIcons] = useState<TabIcon[]>([])

  useEffect(() => {
    if (isPending) return
    let cancelled = false
    void drawTabIcons(mark).then((drawn) => {
      if (!cancelled) setIcons(drawn)
    })
    return () => {
      cancelled = true
    }
  }, [isPending, mark])

  // Without any, browsers ask the server for a file that is not there.
  if (icons.length === 0) return <link href="data:," rel="icon" />
  return icons.map(({ href, side }) => (
    <link
      key={side}
      href={href}
      rel={side > 32 ? 'apple-touch-icon' : 'icon'}
      sizes={`${side}x${side}`}
      type="image/png"
    />
  ))
}
