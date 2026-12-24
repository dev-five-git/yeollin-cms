'use client'

import { useLayoutEffect, useSyncExternalStore } from 'react'

/** Link of the menu that leads to what is on screen, if the page has told. */
let place: string | undefined
const listeners = new Set<() => void>()

function put(path?: string) {
  place = path
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** For pages that several links of the menu lead to, which differ in the query. */
export function useMenuPlace(path?: string) {
  useLayoutEffect(() => {
    put(path)
    return () => put()
  }, [path])
}

export const usePlaceInMenu = () =>
  useSyncExternalStore(
    subscribe,
    () => place,
    () => undefined,
  )
