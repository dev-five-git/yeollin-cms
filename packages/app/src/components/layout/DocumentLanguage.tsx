'use client'

import { useEffect } from 'react'

import { useLocale } from '@/lib/locale'

/** Screen readers read the title of the tab in the language of the document. */
export function DocumentLanguage() {
  const locale = useLocale()
  useEffect(() => {
    document.documentElement.lang = locale
  }, [locale])
  return null
}
