import { queryOptions } from '@tanstack/react-query'

import { keptWhileEditing, saveSettings } from '@/lib/settings'
import type { Site } from '@/lib/site'

import type { MissingTranslation, SiteLanguage } from './language-draft'
import { complete, type SiteContact, type SiteTexts } from './site-info'

/** Everything that is set about the site, for administrators. */
export interface SiteSettings extends Omit<
  Site,
  'logoDark' | 'logoLight' | 'names'
> {
  adminName: string
  contact: SiteContact
  /** The default one may be among them, for its place. */
  languages: SiteLanguage[]
  missingTranslation: MissingTranslation
  /** By language. */
  texts: Record<string, SiteTexts>
}

async function answerOf<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/site${path}`, init)
  if (!response.ok) throw new Error(`${path} answered ${response.status}`)
  return response.json()
}

export const siteSettingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: async () => complete(await answerOf<SiteSettings>('/settings')),
  queryKey: ['site-settings'],
})

/** `opened` can leave out what a page does not show. */
export const saveSiteSettings = <Shown extends Partial<SiteSettings>>(
  opened: Shown,
  now: Partial<Shown>,
) =>
  saveSettings(
    '/api/site/settings',
    opened,
    now,
    (answer) => complete(answer as unknown as SiteSettings) as unknown as Shown,
  ) as unknown as Promise<{
    others: boolean
    settings: SiteSettings
  }>

/** How much of the content there is in one language. */
export interface LanguageProgress {
  code: string
  collections: {
    /** Finished, also if the default language is newer. */
    complete: number
    /** Those that keep it from becoming the default language. */
    incomplete: number
    label: string
    labelKo: string | null
    name: string
    total: number
  }[]
  /** Keep it from becoming the default language. */
  incomplete: number
  /** More of them that wait in the trash. */
  incompleteInTrash: number
  /** Show on the site as soon as the language is public. */
  published: number
  /** Have anything written in it. */
  written: number
}

export interface LanguagesProgress {
  /** Whatever language they are in. */
  entriesInTrash: number
  /** Codes of those that would take over what they lack from the default language. */
  lacking: string[]
  /** The default language first, and those taken off the site at the end. */
  languages: LanguageProgress[]
}

export const languagesProgressQuery = queryOptions({
  queryFn: () => answerOf<LanguagesProgress>('/languages/progress'),
  queryKey: ['site-languages-progress'],
  // Someone may be translating right now.
  staleTime: 0,
})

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
