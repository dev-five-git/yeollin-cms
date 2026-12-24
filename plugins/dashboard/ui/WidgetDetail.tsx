'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useSearchParams } from 'next/navigation'
import { Suspense, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { downloadExcel } from '@/lib/excel'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { DashboardError, dashboardQuery, detailQuery, type Period } from './api'
import { BarChart } from './BarChart'
import { groupingOf, toBars } from './bars'
import { dashboardText, shortBars } from './dashboard-text'
import { PartCharts } from './PartCharts'
import { PartTable } from './PartTable'
import { PeriodBar } from './PeriodBar'
import { PeriodSummary } from './PeriodSummary'
import { PeriodTable } from './PeriodTable'
import { WidgetFailure } from './WidgetFailure'

const FIRST: Period = { days: 30 }

/** Everything behind one chart of the dashboard. Figma: SA-01 (10:43877). */
export function WidgetDetail() {
  return (
    // The address names the widget, and is only known in the browser.
    <Suspense>
      <Detail />
    </Suspense>
  )
}

function Detail() {
  const id = useSearchParams().get('id') ?? ''
  const locale = useLocale()
  const text = dashboardText(locale)
  const [period, setPeriod] = useState(FIRST)
  const [view, setView] = useState<'chart' | 'table'>('chart')
  const [split, setSplit] = useState<'parts' | 'total'>('total')
  const [menuOpen, setMenuOpen] = useState(false)

  // Always asked for, because its last day tells what today is at the site.
  const latest = useQuery(detailQuery(id, FIRST))
  const { data, error, isPlaceholderData, refetch } = useQuery({
    ...detailQuery(id, period),
    placeholderData: keepPreviousData,
  })
  const listed = useQuery(dashboardQuery).data?.widgets.find(
    (widget) => widget.id === id,
  )

  if (latest.error instanceof DashboardError) {
    if (latest.error.status === 404) return <ErrorPage kind="missing" />
    if (latest.error.status === 403) return <ErrorPage kind="forbidden" />
  }
  // A number has no details.
  if (latest.data && !latest.data.chart) return <ErrorPage kind="missing" />

  const failed = Boolean(error) && (!data || isPlaceholderData)
  const chart = failed ? undefined : data?.chart
  const title = (latest.data?.title ?? listed?.title)?.[locale] ?? ''
  const unit = chart?.unit[locale] ?? ''
  const bars = chart ? toBars(chart.days) : undefined
  const grouping = text.groupings[groupingOf(chart?.days.length ?? 30)]
  const subject = latest.data?.chart?.subject[locale] ?? ''
  const heading = subject ? grouping.title(subject) : title
  // A single one is the same as the whole.
  const kind = data?.parts && data.parts.items.length > 1 && data.parts.title
  const parts =
    kind && chart
      ? data.parts?.items.map(({ counts, id: part, name }) => ({
          bars: toBars(
            chart.days.map(({ date }, day) => ({ count: counts[day], date })),
          ),
          counts,
          id: part,
          name: name[locale],
          total: counts.reduce((sum, count) => sum + count, 0),
        }))
      : undefined
  const shownParts = split === 'parts' ? parts : undefined
  // The table spells out the days of every row instead.
  const short =
    view === 'chart' && bars?.some((bar) => bar.count)
      ? shortBars(bars, text)
      : ''
  const about = latest.data?.chart?.note?.[locale]
  const note = [about, short && text.chart.sentence(short) + (about ? '.' : '')]
    .filter(Boolean)
    .join(' ')

  const download = async () => {
    if (!chart) return
    const { days } = chart
    const from = days[0].date
    const to = days[days.length - 1].date
    try {
      await downloadExcel(
        `${title}_${from}_${to}`,
        [
          text.groupings.day.column,
          ...(parts?.map(({ name }) => `${name} (${unit})`) ?? []),
          `${parts ? text.detail.total : subject} (${unit})`,
        ],
        [
          ...days.map((day, index) => [
            day.date,
            ...(parts?.map(({ counts }) => counts[index]) ?? []),
            day.count,
          ]),
          [
            text.detail.total,
            ...(parts?.map(({ total }) => total) ?? []),
            days.reduce((sum, day) => sum + day.count, 0),
          ],
        ],
      )
    } catch {
      showToast(text.detail.downloadFailed, 'error')
    }
  }

  return (
    <PageBody
      action={
        <>
          <Box display={['none', 'block']}>
            <Button
              disabled={!chart}
              icon={<DownloadSimpleIcon aria-hidden="true" size={20} />}
              onClick={() => void download()}
              variant="secondary"
            >
              {text.detail.download}
            </Button>
          </Box>
          <Box
            display={['block', 'none']}
            selectors={{ '& > button': { px: '13px' } }}
          >
            <Button
              aria-haspopup="dialog"
              aria-label={text.detail.menu}
              onClick={() => setMenuOpen(true)}
              variant="secondary"
            >
              <DotsThreeVerticalIcon aria-hidden="true" size={20} />
            </Button>
          </Box>
          <ActionSheet
            actions={[
              {
                disabled: !chart,
                icon: <DownloadSimpleIcon size={16} />,
                label: text.detail.download,
                onSelect: () => void download(),
              },
            ]}
            label={text.detail.menu}
            onClose={() => setMenuOpen(false)}
            open={menuOpen}
          />
        </>
      }
      back={{ href: '/', label: text.back }}
      title={title || text.detail.title}
    >
      <PeriodBar
        locale={locale}
        onChange={setPeriod}
        text={text}
        today={latest.data?.chart?.days.at(-1)?.date}
        value={period}
      />
      <VStack
        aria-busy={isPlaceholderData && !failed}
        gap="16px"
        // The period before stays until the new one is there.
        opacity={isPlaceholderData && !failed ? 0.5 : 1}
        transition="opacity 160ms ease-out"
      >
        <PeriodSummary
          chart={chart}
          locale={locale}
          previousTotal={data?.previousTotal ?? 0}
          text={text}
        />
        <VStack
          as="section"
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="16px"
          p={['16px', '24px']}
        >
          <Flex
            alignItems={[kind ? 'stretch' : 'center', 'center']}
            flexDirection={[kind ? 'column' : 'row', 'row']}
            gap="12px"
            minH="44px"
          >
            <VStack flex={[kind ? 'none' : '1', '1']} gap="2px" minW="0">
              <Text
                as="h2"
                color="$title"
                m="0"
                typography="h3"
                wordBreak="keep-all"
              >
                {heading}
              </Text>
              {note && (
                <Text
                  color="$caption"
                  typography="caption"
                  wordBreak="keep-all"
                >
                  {note}
                </Text>
              )}
            </VStack>
            <Flex flexShrink={0} flexWrap="wrap" gap="12px">
              {kind && (
                <SegmentedControl
                  label={text.detail.split}
                  onChange={setSplit}
                  options={[
                    { label: text.detail.total, value: 'total' },
                    { label: text.detail.byPart(kind[locale]), value: 'parts' },
                  ]}
                  value={split}
                />
              )}
              <SegmentedControl
                label={text.detail.view}
                onChange={setView}
                options={[
                  { label: text.detail.chart, value: 'chart' },
                  { label: text.detail.table, value: 'table' },
                ]}
                value={view}
              />
            </Flex>
          </Flex>
          {failed ? (
            <VStack gap="16px" minH="200px">
              <WidgetFailure
                onRetry={() => {
                  void refetch()
                  if (latest.isError) void latest.refetch()
                }}
                text={text}
                title={title || text.detail.title}
              />
            </VStack>
          ) : shownParts && bars ? (
            view === 'table' ? (
              <PartTable
                bars={bars}
                column={grouping.column}
                locale={locale}
                parts={shownParts}
                text={text}
                title={heading}
                unit={unit}
              />
            ) : (
              <PartCharts
                locale={locale}
                parts={shownParts}
                text={text}
                unit={unit}
              />
            )
          ) : view === 'table' && bars ? (
            <PeriodTable
              bars={bars}
              column={grouping.column}
              locale={locale}
              text={text}
              title={heading}
              unit={unit}
            />
          ) : (
            <BarChart
              barHeight={144}
              bars={bars}
              locale={locale}
              text={text}
              unit={unit}
            />
          )}
        </VStack>
      </VStack>
    </PageBody>
  )
}
