'use client'

import { usePathname, useRouter } from 'next/navigation'

/** Sent before a button leads to another page. Edits that are not saved stop it. */
export const LEAVING = 'yeollin:leaving'

/** Marks the second entry of a page in the history of the tab, with which `LeaveGuard` asks. */
export const GUARD = 'yeollinGuard'

/** Takes that entry away, and goes on. The router must not hear of it, or it loads the page again. */
function withoutGuard(goOn: () => void) {
  if (!window.history.state?.[GUARD]) return goOn()
  const onBack = (event: PopStateEvent) => {
    event.stopImmediatePropagation()
    goOn()
  }
  window.addEventListener('popstate', onBack, { capture: true, once: true })
  window.history.back()
}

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
    // Otherwise going back would open once more what people have just closed.
    if (replace) withoutGuard(() => router.replace(href))
    else router.push(href)
    return true
  }
}
