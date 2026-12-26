'use client'

import { DatePicker } from '@devup-ui/components'
import { Box, css, Flex, Text } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import { periodText } from './period-text'

/** One day. Figma: 02_Components / Date. */
export function DayField({
  disabled,
  empty,
  invalid,
  label,
  locale,
  min,
  onChange,
  tooEarly,
  value,
  width = '100%',
}: {
  disabled?: boolean
  /** What it means to leave the day out. Without it there has to be one. */
  empty?: string
  invalid?: boolean
  label: string
  locale: Locale
  min?: string
  onChange: (day: string) => void
  /** What to say about a day before the first one. */
  tooEarly: string
  /** Such as 2026-11-09. */
  value: string
  width?: string
}) {
  const { back: _, calendar: _calendar, ...labels } = periodText(locale)
  return (
    <Box
      pos="relative"
      selectors={{ '&:focus-within > [data-empty]': { display: 'none' } }}
      w={width}
    >
      <DatePicker
        aria-label={label}
        classNames={{
          field: css({
            h: ['48px', '40px'],
            selectors: {
              '& > button': { pos: 'relative' },
              // Fingers need more room than the 16px that show.
              '& > button::before': {
                content: '""',
                inset: '-14px',
                pos: 'absolute',
              },
            },
          }),
        }}
        colors={{
          icon: 'var(--caption)',
          inputBackground: 'var(--innerBg)',
          inputDisabledBackground: 'var(--gray100)',
          inputDisabledText: 'var(--gray400)',
          primary20: 'var(--primaryBg)',
          primaryBackground: 'var(--primaryBg)',
          primaryFocus: 'var(--primary)',
        }}
        disabled={disabled}
        error={invalid}
        labels={{ ...labels, calendar: label, outOfRange: () => tooEarly }}
        locale={locale}
        min={min}
        onChange={(day) => {
          if (day || empty !== undefined) onChange(day)
        }}
        value={value}
        width="100%"
      />
      {empty !== undefined && !value && (
        // Stands on the empty boxes until someone types into them.
        <Flex
          alignItems="center"
          bg={disabled ? '$gray100' : '$innerBg'}
          bottom="1px"
          data-empty
          left="12px"
          pointerEvents="none"
          pos="absolute"
          right="36px"
          top="1px"
        >
          <Text color={disabled ? '$gray400' : '$caption'} typography="body">
            {empty}
          </Text>
        </Flex>
      )}
    </Box>
  )
}
