'use client'

import { usePathname, useRouter } from 'next/navigation'

/** Sent before a button leads to another page. Edits that are not saved stop it. */
export const LEAVING = 'yeollin:leaving'

/**
 * Leads to another page from a button, the way a link does: someone with edits is
 * asked first. Tells whether it went there at once.
 */
export function useVisit() {
  const router = useRouter()
  const pathname = usePathname()
  return (href: string, { replace = false } = {}): boolean => {
    const elsewhere = href !== pathname + window.location.search
    const event = new CustomEvent(LEAVING, { cancelable: true, detail: href })
    if (elsewhere && !window.dispatchEvent(event)) return false
    if (replace) router.replace(href)
    else router.push(href)
    return true
  }
}
