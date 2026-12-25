'use client'

import { Box, VStack } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { SelectField } from '@/components/common/SelectField'
import { useChoosesPeriods } from '@/components/layout/build-context'
import { useLocale } from '@/lib/locale'
import { RETENTION_MONTHS, retentionName } from '@/lib/retention'

import type { FormPeriod, Outlook } from './api'
import type { FormText } from './form-text'

export const PERIOD = 'form-period'
const OF_SITE = 'site'
const ENDLESS = 'endless'

/** What to know about the responses that are there. */
function noticeOf(
  outlook: (Outlook & { begins: boolean }) | undefined,
  { first, off }: FormText['period'],
) {
  if (!outlook) return
  const { begins, overdue, planned } = outlook
  if (!begins) {
    return planned > 0
      ? { description: off.text, title: off.title(planned) }
      : undefined
  }
  return overdue > 0
    ? {
        description: `${first.text} ${first.stays}`,
        title: first.title(overdue),
      }
    : { description: first.stays, title: first.none }
}

/**
 * For how long the responses of a form stay. Figma: 10:14499, 292:162622, 292:162657,
 * 305:184662, and 305:184732.
 */
export function PeriodField({
  locked,
  onChange,
  outlook,
  outrun,
  siteMonths,
  text,
  value,
}: {
  /** Only administrators change it once there are responses. */
  locked: boolean
  onChange: (period: FormPeriod) => void
  outlook?: Outlook & { begins: boolean }
  /** The first response came in while someone was changing it. */
  outrun?: 'alone' | 'withOthers'
  siteMonths: number | null
  text: FormText
  value: FormPeriod
}) {
  const locale = useLocale()
  const hasSitePeriod = useChoosesPeriods()
  const words = text.period
  const never = retentionName(null, locale)
  const site = {
    // Without a place to choose the one of the site, there is nothing to follow.
    label: hasSitePeriod
      ? words.ofSite(retentionName(siteMonths, locale))
      : never,
    value: OF_SITE,
  }
  const chosen = value.ofSite ? OF_SITE : String(value.months ?? ENDLESS)
  const notice = outrun
    ? {
        description:
          outrun === 'alone'
            ? words.outrun.text
            : `${words.outrun.text} ${words.outrun.others}`,
        title: words.outrun.title,
      }
    : noticeOf(outlook, words)
  return (
    <VStack gap="8px" id={`${PERIOD}-part`}>
      <SelectField
        disabled={locked}
        help={locked ? words.lockedHelp : words.help}
        id={PERIOD}
        label={words.label}
        onChange={(next) =>
          onChange({
            months: next === OF_SITE || next === ENDLESS ? null : Number(next),
            ofSite: next === OF_SITE,
          })
        }
        options={[
          site,
          ...(hasSitePeriod || chosen === ENDLESS
            ? [{ label: never, value: ENDLESS }]
            : []),
          ...RETENTION_MONTHS.map((months) => ({
            label: retentionName(months, locale),
            value: String(months),
          })),
        ]}
        value={chosen}
      />
      {notice && (
        <Box>
          <Alert {...notice} tone="warning" />
        </Box>
      )}
    </VStack>
  )
}
