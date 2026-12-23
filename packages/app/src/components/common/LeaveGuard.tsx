'use client'

import { useRouter } from 'next/navigation'
import { useEffect, useState } from 'react'

import { LeaveDialog } from '@/components/common/LeaveDialog'
import { SIGNING_OUT } from '@/lib/session'

/** Asks before a link or a closed tab throws edits away. Figma: MD-02. */
export function LeaveGuard() {
  const router = useRouter()
  const [target, setTarget] = useState<string | null>(null)

  useEffect(() => {
    const onUnload = (event: BeforeUnloadEvent) => event.preventDefault()
    // Runs before the router sees the click.
    const onClick = (event: MouseEvent) => {
      const link =
        event.target instanceof Element && event.target.closest('a[href]')
      if (
        !(link instanceof HTMLAnchorElement) ||
        event.button ||
        event.metaKey ||
        event.ctrlKey ||
        event.shiftKey ||
        event.altKey ||
        link.target === '_blank' ||
        link.hasAttribute('download') ||
        link.origin !== window.location.origin ||
        // A jump within the page.
        link.pathname + link.search ===
          window.location.pathname + window.location.search
      ) {
        return
      }
      event.preventDefault()
      event.stopPropagation()
      setTarget(link.getAttribute('href'))
    }
    // Nobody may hold up the end of a session.
    const allowUnload = () =>
      window.removeEventListener('beforeunload', onUnload)
    window.addEventListener(SIGNING_OUT, allowUnload)
    window.addEventListener('beforeunload', onUnload)
    document.addEventListener('click', onClick, true)
    return () => {
      allowUnload()
      window.removeEventListener(SIGNING_OUT, allowUnload)
      document.removeEventListener('click', onClick, true)
    }
  }, [])

  if (target === null) return null
  return (
    <LeaveDialog
      onLeave={() => router.push(target)}
      onStay={() => setTarget(null)}
    />
  )
}
