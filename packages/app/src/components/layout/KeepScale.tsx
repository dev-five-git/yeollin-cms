'use client'

import { usePathname } from 'next/navigation'
import { useEffect } from 'react'

import { keepScale } from '@/lib/keep-scale'

/** Another page may bring the tag anew, without the limit that it had. */
export function KeepScale() {
  const pathname = usePathname()
  useEffect(keepScale, [pathname])
  return null
}
