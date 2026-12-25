'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'

import type { Locale } from './locale'

/** An image that stands for the site. */
export interface Logo {
  height: number
  url: string
  width: number
}

/** What everyone may know, also before signing in. */
export interface Site {
  /** What the admin calls itself. Empty to call it after the site. */
  adminName?: string
  defaultLocale: string
  /** One logo stands in for both backgrounds if there is no other. */
  logoDark?: Logo | null
  logoLight?: Logo | null
  /** In the default language. */
  name: string
  /** By language, where someone has written one. */
  names?: Record<string, string>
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

/** Codes of every content language, also those that are not public yet. */
export const siteLanguagesQuery = queryOptions({
  queryFn: async (): Promise<string[]> => {
    const response = await fetch('/api/site/languages')
    if (!response.ok) throw new Error(`languages answered ${response.status}`)
    return response.json()
  },
  queryKey: ['site', 'languages'],
})

export interface Brand {
  /** By background. Neither is there without a logo. */
  dark?: Logo
  light?: Logo
  /** Single character that stands in for a logo. */
  mark: string
  title: string
}

/** In the language of the admin, if visitors can see that one already. */
export const siteNameOf = (site: Site | undefined, locale: Locale) =>
  site?.names?.[locale] || site?.name

/** What the admin is called without a name of its own. */
export const adminNameOf = (site: string | undefined, locale: Locale) =>
  locale === 'en'
    ? `${site || 'Yeollin CMS'} Admin`
    : `${site || '열린 CMS'} 관리자`

/** Name and logo of the admin. Unnamed sites use the product name. */
export function useBrand(locale: Locale): Brand {
  const site = useQuery(siteQuery).data
  const { adminName, logoDark, logoLight, name } = site ?? {}
  return {
    dark: logoDark ?? logoLight ?? undefined,
    light: logoLight ?? logoDark ?? undefined,
    mark: name?.[0] ?? { en: 'Y', ko: '열' }[locale],
    title: adminName || adminNameOf(siteNameOf(site, locale), locale),
  }
}
