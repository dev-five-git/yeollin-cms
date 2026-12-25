import { useSyncExternalStore } from 'react'

const HOVERS = '(hover: hover)'

const subscribe = (listener: () => void) => {
  const query = window.matchMedia(HOVERS)
  query.addEventListener('change', listener)
  return () => query.removeEventListener('change', listener)
}

/** The same as `useHovers`, for once. */
export const hovers = () => window.matchMedia(HOVERS).matches

/**
 * Whether people point at things before they press them. Where they do not, iPhones take
 * the first touch for pointing if something comes up then, and only press with the next.
 */
export const useHovers = () =>
  useSyncExternalStore(subscribe, hovers, () => true)
