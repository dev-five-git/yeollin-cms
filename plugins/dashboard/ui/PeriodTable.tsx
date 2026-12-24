import { Box } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import type { Bar } from './bars'
import { type DashboardText, withUnit } from './dashboard-text'

/** The bars of a chart as rows, with their sum at the end. */
export function PeriodTable({
  bars,
  column,
  locale,
  text,
  title,
  unit,
}: {
  bars: Bar[]
  /** What a row stands for, such as a week. */
  column: string
  locale: Locale
  text: DashboardText
  title: string
  unit: string
}) {
  const total = bars.reduce((sum, bar) => sum + bar.count, 0)
  const cell = {
    borderBottom: 'solid 1px $borderLight',
    px: '16px',
    py: '14px',
  } as const

  return (
    <Box border="solid 1px $borderLight" borderRadius="12px" overflow="hidden">
      <Box aria-label={title} as="table" borderCollapse="collapse" w="100%">
        <thead>
          <Box as="tr" bg="$gray100">
            <Box
              {...cell}
              as="th"
              borderColor="$border"
              color="$text"
              scope="col"
              textAlign="left"
              typography="body600"
            >
              {column}
            </Box>
            <Box
              {...cell}
              as="th"
              borderColor="$border"
              color="$text"
              scope="col"
              textAlign="right"
              typography="body600"
            >
              {text.detail.total}
            </Box>
          </Box>
        </thead>
        <tbody>
          {bars.map((bar) => (
            <tr key={bar.period}>
              <Box
                {...cell}
                as="th"
                color="$text"
                scope="row"
                textAlign="left"
                typography="body"
              >
                {bar.period}
              </Box>
              <Box
                {...cell}
                as="td"
                color="$text"
                textAlign="right"
                typography="body"
              >
                {withUnit(bar.count, unit, locale)}
              </Box>
            </tr>
          ))}
          <tr>
            <Box
              as="th"
              color="$title"
              px="16px"
              py="14px"
              scope="row"
              textAlign="left"
              typography="body600"
            >
              {text.detail.total}
            </Box>
            <Box
              as="td"
              color="$title"
              px="16px"
              py="14px"
              textAlign="right"
              typography="body600"
            >
              {withUnit(total, unit, locale)}
            </Box>
          </tr>
        </tbody>
      </Box>
    </Box>
  )
}
