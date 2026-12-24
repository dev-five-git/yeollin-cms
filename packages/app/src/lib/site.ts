'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'

import type { Locale } from './locale'
import { changedSettings } from './settings'

export interface Site {
  defaultLocale: string
  name: string
  timeZone: string
}

export const siteQuery = queryOptions({
  queryFn: async (): Promise<Site> => {
    const response = await fetch('/api/site/public')
    if (!response.ok) throw new Error(`site answered ${response.status}`)
    return response.json()
  },
  queryKey: ['site'],
})

/** Everything that is set about the site, for administrators. */
export interface SiteSettings extends Site {
  languages: { code: string; public: boolean }[]
}

export const siteSettingsQuery = queryOptions({
  queryFn: async (): Promise<SiteSettings> => {
    const response = await fetch('/api/site/settings')
    if (!response.ok) throw new Error(`settings answered ${response.status}`)
    return response.json()
  },
  queryKey: ['site-settings'],
})

/** Keeps what someone else changed since the settings were `opened`. */
export async function saveSiteSettings(
  opened: SiteSettings,
  now: Partial<SiteSettings>,
): Promise<SiteSettings> {
  const response = await fetch('/api/site/settings', {
    body: JSON.stringify(changedSettings(opened, now)),
    headers: { 'Content-Type': 'application/json' },
    method: 'PATCH',
  })
  if (!response.ok) throw new Error(`settings answered ${response.status}`)
  return response.json()
}

/** Codes of every content language, also those that are not public yet. */
export const siteLanguagesQuery = queryOptions({
  queryFn: async (): Promise<string[]> => {
    const response = await fetch('/api/site/languages')
    if (!response.ok) throw new Error(`languages answered ${response.status}`)
    return response.json()
  },
  queryKey: ['site', 'languages'],
})

export interface BrandName {
  /** Single character that stands in for a logo. */
  mark: string
  title: string
}

/** What the admin calls itself. Unnamed sites use the product name. */
export function useBrand(locale: Locale): BrandName {
  const name = useQuery(siteQuery).data?.name
  if (locale === 'en') {
    return { mark: name?.[0] ?? 'Y', title: `${name || 'Yeollin CMS'} Admin` }
  }
  return { mark: name?.[0] ?? '열', title: `${name || '열린 CMS'} 관리자` }
}
