'use client'

import { Box, VStack } from '@devup-ui/react'
import { useEffect, useRef } from 'react'

import { Alert } from '@/components/common/Alert'
import { SelectField } from '@/components/common/SelectField'
import { useChoosesPeriods } from '@/components/layout/build-context'
import { useLocale } from '@/lib/locale'
import { RETENTION_MONTHS, retentionName } from '@/lib/retention'

import type { FormPeriod } from './api'
import type { FormText } from './form-text'
import type { PeriodNotice } from './use-period-notice'

export const PERIOD = 'form-period'
const OF_SITE = 'site'
const ENDLESS = 'endless'

/**
 * For how long the responses of a form stay. Figma: 10:14499, 292:162587, 292:162622,
 * 292:162657, 305:184662, 305:184732, and 305:184770.
 */
export function PeriodField({
  locked,
  notice: seen,
  onChange,
  outrun,
  siteMonths,
  text,
  value,
}: {
  /** Only administrators change it once there are responses. */
  locked: boolean
  onChange: (period: FormPeriod) => void
  /** Only for those who can change it. */
  notice?: PeriodNotice
  /** The first response came in while someone was changing it. */
  outrun?: 'alone' | 'withOthers'
  siteMonths?: number | null
  text: FormText
  value: FormPeriod
}) {
  const locale = useLocale()
  // One that is chosen still counts in an application without the place to choose it.
  const hasSitePeriod = useChoosesPeriods() || typeof siteMonths === 'number'
  const words = text.period
  const never = retentionName(null, locale)
  const site = {
    label: !hasSitePeriod
      ? never
      : siteMonths === undefined
        ? words.ofSiteShort
        : words.ofSite(
            siteMonths === null
              ? words.unset
              : retentionName(siteMonths, locale),
          ),
    value: OF_SITE,
  }
  const chosen = value.ofSite ? OF_SITE : String(value.months ?? ENDLESS)
  const missed: PeriodNotice | undefined = outrun && {
    description:
      outrun === 'alone'
        ? words.outrun.text
        : `${words.outrun.text} ${words.outrun.others}`,
    title: words.outrun.title,
    tone: 'warning',
  }
  const notice = missed ?? (locked ? undefined : seen)
  /** Once someone chooses. The form opens at the top, whatever there is to know. */
  const chose = useRef(false)
  const box = useRef<HTMLDivElement>(null)
  const said = notice && `${notice.title} ${notice.description}`
  // On mobile it comes up behind the bar with the button that it is about.
  useEffect(() => {
    if (said && chose.current) box.current?.scrollIntoView({ block: 'nearest' })
  }, [said])

  return (
    <VStack gap="8px" id={`${PERIOD}-part`} scrollMarginTop="72px">
      <SelectField
        disabled={locked}
        help={locked ? words.lockedHelp : words.help}
        id={PERIOD}
        label={words.label}
        onChange={(next) => {
          chose.current = true
          onChange({
            months: next === OF_SITE || next === ENDLESS ? null : Number(next),
            ofSite: next === OF_SITE,
          })
        }}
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
        <Box
          ref={box}
          // Below the header, and above the bar.
          scrollMarginBottom="calc(var(--above-bar, 0px) + 8px)"
          scrollMarginTop="72px"
        >
          <Alert {...notice} />
        </Box>
      )}
    </VStack>
  )
}
