import { usePlugins } from '@/components/layout/build-context'
import type { Locale } from '@/lib/locale'
import type { Plugin } from '@/lib/plugins'
import { retentionName } from '@/lib/retention'

import type { FormPeriod } from './api'
import { formText } from './form-text'

/**
 * Whether forms can follow the period of the site. One that is chosen still counts in an
 * application without the place to choose it.
 */
export const hasSitePeriod = (plugins: Plugin[], siteMonths: unknown) =>
  typeof siteMonths === 'number' ||
  plugins.some(({ chooses_periods }) => chooses_periods)

export const useHasSitePeriod = (siteMonths: unknown) =>
  hasSitePeriod(usePlugins(), siteMonths)

/** Such as 3개월, for a list of what changed. */
export const periodName = (
  { months, ofSite }: FormPeriod,
  followsSite: boolean,
  locale: Locale,
) =>
  ofSite && followsSite
    ? formText(locale).period.ofSiteShort
    : retentionName(ofSite ? null : months, locale)
