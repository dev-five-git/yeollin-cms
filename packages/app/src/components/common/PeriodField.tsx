'use client'

import { PeriodPicker } from '@devup-ui/components'
import { Box, css, Flex, Text } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import { periodText } from './period-text'

/** Three years, one of them a leap year. The server has the same limit. */
const MAX_DAYS = 1096
/** As long as records can be kept, for periods that have a first day. */
const ALL_DAYS = 3660

/** First and last day of a period, up to today. */
export function PeriodField({
  empty,
  label,
  locale,
  min,
  onChange,
  range,
  today,
}: {
  /** What it means to leave the days out. Without it there have to be some. */
  empty?: string
  label: string
  locale: Locale
  /** The first day that has something, if older ones are deleted. */
  min?: string
  onChange: (range: { from: string; to: string }) => void
  /** Both days, or two empty texts if they can be left out. */
  range?: { from: string; to: string }
  /** Today at the site, once known. */
  today?: string
}) {
  const field = (
    <PeriodPicker
      aria-label={label}
      classNames={{ field: css({ h: ['48px', '40px'] }) }}
      colors={{
        icon: 'var(--caption)',
        inputBackground: 'var(--innerBg)',
        primary20: 'var(--primaryBg)',
        primaryBackground: 'var(--primaryBg)',
        primaryFocus: 'var(--primary)',
      }}
      disabled={!range}
      labels={periodText(locale)}
      locale={locale}
      max={today}
      maxDays={min ? ALL_DAYS : MAX_DAYS}
      min={min}
      onChange={({ end, start }) => {
        if ((start && end) || (empty !== undefined && !start && !end)) {
          onChange({ from: start, to: end })
        }
      }}
      placeholder={empty}
      value={
        range ? { end: range.to, start: range.from } : { end: '', start: '' }
      }
      width="100%"
    />
  )
  if (empty === undefined) return field
  return (
    <Box
      pos="relative"
      selectors={{ '&:focus-within > [data-empty]': { display: 'none' } }}
    >
      {field}
      {!range?.from && (
        // Stands on the empty boxes until someone types into them.
        <Flex
          alignItems="center"
          bg="$innerBg"
          bottom="1px"
          data-empty
          left="12px"
          pointerEvents="none"
          pos="absolute"
          right="36px"
          top="1px"
        >
          <Text color="$text" typography="body">
            {empty}
          </Text>
        </Flex>
      )}
    </Box>
  )
}
