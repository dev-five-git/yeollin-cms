import { queryOptions } from '@tanstack/react-query'

import { keptWhileEditing, saveSettings } from '@/lib/settings'
import type { Site } from '@/lib/site'

/** Everything that is set about the site, for administrators. */
export interface SiteSettings extends Omit<Site, 'logoDark' | 'logoLight'> {
  adminName: string
  languages: { code: string; public: boolean }[]
}

async function answerOf<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/site${path}`, init)
  if (!response.ok) throw new Error(`${path} answered ${response.status}`)
  return response.json()
}

export const siteSettingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => answerOf<SiteSettings>('/settings'),
  queryKey: ['site-settings'],
})

export const saveSiteSettings = (
  opened: SiteSettings,
  now: Partial<SiteSettings>,
) => saveSettings('/api/site/settings', opened, now)

export const BACKGROUNDS = ['light', 'dark'] as const
/** What a logo is drawn for. */
export type Background = (typeof BACKGROUNDS)[number]

export interface LogoFile {
  fileName: string
  sizeBytes: number
  url: string
}

export type Logos = Record<Background, LogoFile | null>

export const logosQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => answerOf<Logos>('/logos'),
  queryKey: ['site-logos'],
})

/** Another logo for one background, or none. */
export function saveLogo(background: Background, file: File | null) {
  if (!file)
    return answerOf<Logos>(`/logos/${background}`, { method: 'DELETE' })
  const body = new FormData()
  body.set('file', file)
  return answerOf<Logos>(`/logos/${background}`, { body, method: 'PUT' })
}
