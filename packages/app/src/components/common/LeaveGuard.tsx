'use client'

import { useRouter } from 'next/navigation'
import { useEffect, useRef, useState } from 'react'

import { LeaveDialog, type LeaveText } from '@/components/common/LeaveDialog'
import { LEAVING } from '@/lib/leave'
import { SIGNING_OUT } from '@/lib/session'

/** Marks the second entry of a page in the history of the tab. */
const GUARD = 'yeollinGuard'

/** Asks before a link, a button, or a closed tab throws edits away. Figma: MD-02. */
export function LeaveGuard({ text }: { text?: LeaveText }) {
  const router = useRouter()
  const [target, setTarget] = useState<string | null>(null)
  const [goingBack, setGoingBack] = useState(false)
  // The next page may open anew, which the browser would ask about once more.
  const agreed = useRef(false)

  useEffect(() => {
    const onUnload = (event: BeforeUnloadEvent) => {
      if (!agreed.current) event.preventDefault()
    }
    // Runs before the router sees the click.
    const onClick = (event: MouseEvent) => {
      const link =
        event.target instanceof Element && event.target.closest('a[href]')
      if (
        !(link instanceof HTMLAnchorElement) ||
        // Part of a text that is being written.
        link.isContentEditable ||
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
    const onLeaving = (event: Event) => {
      event.preventDefault()
      setTarget((event as CustomEvent<string>).detail)
    }
    // Nobody may hold up the end of a session.
    const allowUnload = () =>
      window.removeEventListener('beforeunload', onUnload)
    window.addEventListener(SIGNING_OUT, allowUnload)
    window.addEventListener('beforeunload', onUnload)
    window.addEventListener(LEAVING, onLeaving)
    document.addEventListener('click', onClick, true)
    return () => {
      allowUnload()
      window.removeEventListener(SIGNING_OUT, allowUnload)
      window.removeEventListener(LEAVING, onLeaving)
      document.removeEventListener('click', onClick, true)
    }
  }, [])

  useEffect(() => {
    // A second entry for this page, so going back first arrives here again.
    const stay = () =>
      window.history.pushState(
        { ...window.history.state, [GUARD]: true },
        '',
        window.location.href,
      )
    const address = window.location.href
    // The entry is still there from edits that were saved. On top of another one,
    // going back would arrive at it and not ask.
    if (!window.history.state?.[GUARD]) stay()
    const onBack = (event: PopStateEvent) => {
      if (window.location.href !== address) return
      // Back from something that was opened on this page.
      if (event.state?.[GUARD]) return
      // The router would load the page again and drop what was typed.
      event.stopImmediatePropagation()
      stay()
      setGoingBack(true)
    }
    window.addEventListener('popstate', onBack, true)
    return () => window.removeEventListener('popstate', onBack, true)
  }, [])

  const leave = (go: () => void) => () => {
    agreed.current = true
    go()
  }
  if (goingBack) {
    return (
      <LeaveDialog
        // Past the second entry and this page.
        onLeave={leave(() => window.history.go(-2))}
        onStay={() => setGoingBack(false)}
        text={text}
      />
    )
  }
  if (target === null) return null
  return (
    <LeaveDialog
      onLeave={leave(() => router.push(target))}
      onStay={() => setTarget(null)}
      text={text}
    />
  )
}
