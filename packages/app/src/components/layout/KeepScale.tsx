'use client'

import { usePathname } from 'next/navigation'
import { useEffect } from 'react'

import { isApplePhoneOrTablet } from '@/lib/apple'

const LIMIT = 'maximum-scale=1'

/**
 * Safari on iPhones enlarges the page once someone goes to a field with letters below
 * 16px, and leaves it like that, so that the buttons at the bottom are cut off. It does not
 * with a limit, and people can still enlarge the page themselves. Other browsers would
 * keep them from that, so only Apple's get one.
 */
export function KeepScale() {
  const pathname = usePathname()
  // Another page may bring the tag anew.
  useEffect(() => {
    if (!isApplePhoneOrTablet()) return
    const tag = document.querySelector<HTMLMetaElement>('meta[name=viewport]')
    if (tag && !tag.content.includes(LIMIT)) tag.content += `, ${LIMIT}`
  }, [pathname])
  return null
}
