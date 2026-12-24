'use client'

import { useEffect, useId, useSyncExternalStore } from 'react'

export interface ToastMessage {
  id: number
  message: string
  tone: 'error' | 'info' | 'success'
}

const VISIBLE_MS = 5000

let current: ToastMessage | null = null
let sequence = 0
let timer: ReturnType<typeof setTimeout> | undefined
const listeners = new Set<() => void>()

function publish(next: ToastMessage | null) {
  current = next
  listeners.forEach((listener) => listener())
}

export function dismissToast() {
  clearTimeout(timer)
  publish(null)
}

/** Close an error with the screen that it is about. */
export function dismissError() {
  if (current?.tone === 'error') dismissToast()
}

/**
 * Confirm a finished action. A newer message replaces the one on screen. Errors
 * stay until someone closes them or leaves the screen, as they may take longer
 * to read.
 */
export function showToast(
  message: string,
  tone: ToastMessage['tone'] = 'success',
) {
  clearTimeout(timer)
  sequence += 1
  publish({ id: sequence, message, tone })
  if (tone !== 'error') timer = setTimeout(() => publish(null), VISIBLE_MS)
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** Where messages can show, with the page first and the newest dialog last. */
const places: string[] = []

/**
 * The message to show in this place. An open dialog covers the page and
 * everything on it, so messages show in the dialog instead.
 */
export function useToast(inDialog: boolean): ToastMessage | null {
  const place = useId()
  useEffect(() => {
    if (inDialog) places.push(place)
    else places.unshift(place)
    publish(current)
    return () => {
      places.splice(places.indexOf(place), 1)
      publish(current)
    }
  }, [inDialog, place])
  return useSyncExternalStore(
    subscribe,
    () => (places.at(-1) === place ? current : null),
    () => null,
  )
}
