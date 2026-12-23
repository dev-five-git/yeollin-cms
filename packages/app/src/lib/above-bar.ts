'use client'

import { type RefObject, useEffect } from 'react'

/** Toasts read it to stay above the bar. */
const ABOVE_BAR = '--above-bar'

/** Keeps toasts off a bar at the bottom of the screen while it is there. */
export function useAboveBar(bar: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const root = document.documentElement
    const measure = () => {
      if (!bar.current) return
      const { height, top } = bar.current.getBoundingClientRect()
      // Some bars are only there on mobile.
      if (height === 0) {
        root.style.removeProperty(ABOVE_BAR)
        return
      }
      const gap = window.innerWidth < 640 ? 8 : 16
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
  }, [bar])
}
