'use client'

import { css, Flex, Text, VStack } from '@devup-ui/react'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'
import { useQuery } from '@tanstack/react-query'
import Link from 'next/link'

import { Skeleton } from '@/components/common/Skeleton'
import { chartQuery, type WidgetSummary } from '@/lib/dashboard'
import type { Locale } from '@/lib/locale'

import { BarChart } from './BarChart'
import { toBars } from './bars'
import { type DashboardText, shortBars, withUnit } from './dashboard-text'
import { WidgetFailure } from './WidgetFailure'

const DAYS = 30

/** Trend over the last 30 days. */
export function ChartWidget({
  locale,
  text,
  widget,
}: {
  locale: Locale
  text: DashboardText
  widget: WidgetSummary
}) {
  const { data, isError, refetch } = useQuery(
    chartQuery(widget.id, { days: DAYS }),
  )
  const title = widget.title[locale]
  const chart = data?.chart
  const unit = chart?.unit[locale] ?? ''
  const total = chart?.days.reduce((sum, day) => sum + day.count, 0) ?? 0
  const bars = chart && toBars(chart.days)
  const note = bars && total ? shortBars(bars, text) : ''

  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      gridColumn="span 2"
      // As high as two numbers, which then fill the space next to it.
      gridRow={['auto', null, 'span 2']}
      minW="0"
      p={['16px', '24px']}
    >
      <Flex alignItems="center" gap="8px">
        <VStack flex="1" gap="2px" minW="0">
          <Text
            as="h2"
            color="$caption"
            m="0"
            typography="body"
            wordBreak="keep-all"
          >
            {title}
          </Text>
          <Flex alignItems="center" minH="20px">
            {chart ? (
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {text.chart.total(DAYS, withUnit(total, unit, locale))}
                {note && ` · ${note}`}
              </Text>
            ) : (
              !isError && <Skeleton height="12px" width="112px" />
            )}
          </Flex>
        </VStack>
        <Link
          aria-label={`${title} ${text.more}`}
          className={css({
            _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
            _hover: { color: '$text' },
            alignItems: 'center',
            borderRadius: '4px',
            color: '$caption',
            display: 'flex',
            flexShrink: 0,
            gap: '2px',
            minH: ['44px', '24px'],
            textDecoration: 'none',
            typography: 'caption600',
          })}
          href={widget.path ?? '/'}
        >
          {text.more}
          <CaretRightIcon aria-hidden="true" size={16} />
        </Link>
      </Flex>
      {isError && !data ? (
        <VStack gap="16px" minH="172px">
          <WidgetFailure
            onRetry={() => void refetch()}
            text={text}
            title={title}
          />
        </VStack>
      ) : (
        <BarChart
          barHeight={116}
          bars={bars ?? undefined}
          locale={locale}
          text={text}
          unit={unit}
        />
      )}
    </VStack>
  )
}
