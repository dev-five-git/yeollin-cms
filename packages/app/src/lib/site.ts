'use client'

import { queryOptions, useQuery } from '@tanstack/react-query'

import type { Locale } from './locale'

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
