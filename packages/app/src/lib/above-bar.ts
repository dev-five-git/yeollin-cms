'use client'

import { type RefObject, useEffect } from 'react'

/** Toasts read it to stay above the bar. */
const ABOVE_BAR = '--above-bar'
/** Room for a toast of four lines with the space around it. */
const TOAST_ROOM = 180

/** Keeps toasts off a bar at the bottom of the screen while it is there. */
export function useAboveBar(bar: RefObject<HTMLElement | null>, gap: number) {
  useEffect(() => {
    const root = document.documentElement
    const measure = () => {
      if (!bar.current) return
      const { bottom, height, top } = bar.current.getBoundingClientRect()
      // Some bars are only there on mobile, and others end with a short list, so
      // that toasts have their usual place below them.
      if (height === 0 || window.innerHeight - bottom >= TOAST_ROOM) {
        root.style.removeProperty(ABOVE_BAR)
        return
      }
      root.style.setProperty(ABOVE_BAR, `${window.innerHeight - top + gap}px`)
    }
    const observer = new ResizeObserver(measure)
    if (bar.current) observer.observe(bar.current)
    window.addEventListener('resize', measure)
    // Where the list ends, the bar moves up with it.
    window.addEventListener('scroll', measure, true)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', measure)
      window.removeEventListener('scroll', measure, true)
      root.style.removeProperty(ABOVE_BAR)
    }
  }, [bar, gap])
}
