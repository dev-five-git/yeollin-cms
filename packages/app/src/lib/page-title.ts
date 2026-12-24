'use client'

import { usePathname } from 'next/navigation'
import { useEffect } from 'react'

import { useLocale } from './locale'
import { useBrand } from './site'

/** Whether the page on screen has named the tab itself. */
let named = false

/**
 * Names the tab after the page and the site, in the language of the admin. The
 * exported files cannot know either.
 */
export function usePageTitle(page: string) {
  const { title: admin } = useBrand(useLocale())
  useEffect(() => {
    named = true
    document.title = `${page} - ${admin}`
    return () => {
      named = false
    }
  }, [admin, page])
}

/** For pages that do not name themselves. */
export function useDefaultTitle(page?: string) {
  const { title: admin } = useBrand(useLocale())
  const pathname = usePathname()
  // The effects of the page itself run before those of what is around it.
  useEffect(() => {
    if (!named) document.title = page ? `${page} - ${admin}` : admin
  }, [admin, page, pathname])
}
