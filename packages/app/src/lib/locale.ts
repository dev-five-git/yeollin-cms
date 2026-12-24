'use client'

import { useSyncExternalStore } from 'react'

export type Locale = 'en' | 'ko'

export const LOCALES: { id: Locale; name: string }[] = [
  { id: 'ko', name: '한국어' },
  { id: 'en', name: 'English' },
]

const STORAGE_KEY = 'yeollin_locale'
const listeners = new Set<() => void>()

/** For what is drawn without React. Components follow `useLocale`. */
export function readLocale(): Locale {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'en' ? 'en' : 'ko'
  } catch {
    return 'ko'
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

const readOnServer = (): Locale => 'ko'

export function setLocale(locale: Locale) {
  try {
    localStorage.setItem(STORAGE_KEY, locale)
  } catch {
    // Without storage the choice cannot be kept, so the default stays.
  }
  listeners.forEach((listener) => listener())
}

/** Language of the admin interface, shared by every tab of this browser. */
export function useLocale(): Locale {
  return useSyncExternalStore(subscribe, readLocale, readOnServer)
}
