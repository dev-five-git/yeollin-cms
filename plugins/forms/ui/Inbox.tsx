'use client'

import { Box, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { type MouseEvent, Suspense, useEffect, useRef, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { ExportDialog } from '@/components/common/ExportDialog'
import { PeriodField } from '@/components/common/PeriodField'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { daysBefore, timeAt, todayAt } from '@/lib/days'
import { downloadExcel } from '@/lib/excel'
import type { ExportReason } from '@/lib/export-reason'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { OVERVIEW_KEY } from '@/lib/overview'
import { marksText } from '@/lib/press-row'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  exportSubmissions,
  formsQuery,
  type SubmissionConditions,
  submissionListKey,
  type SubmissionRow,
  submissionsQuery,
} from './api'
import { answerText, inboxText } from './inbox-text'
import { SubmissionDetail } from './SubmissionDetail'

const PRESETS = [1, 7, 30, 90] as const
/** Shown without any condition in the address. */
const USUAL_DAYS = 30

const DATE = /^\d{4}-\d{2}-\d{2}$/

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

interface Address extends SubmissionConditions {
  page: number
  pageSize: number
  /** Id of the response that is open. */
  response: string
}

/** The conditions and the open response, so they survive a reload and a return. */
function useAddress() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const [from, to] = [params.get('from') ?? '', params.get('to') ?? '']
  const address: Address = {
    formId: params.get('form') ?? '',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    pageSize:
      PAGE_SIZES.find((size) => size === Number(params.get('pageSize'))) ??
      PAGE_SIZES[0],
    period:
      DATE.test(from) && DATE.test(to) && from <= to
        ? { from, to }
        : {
            days:
              PRESETS.find((days) => days === Number(params.get('days'))) ??
              USUAL_DAYS,
          },
    response: params.get('response') ?? '',
    search: params.get('search') ?? '',
  }

  /** Other conditions start at the first page again, without an open response. */
  const change = (
    changes: Partial<Address>,
    how: 'push' | 'replace' = 'replace',
  ) => {
    const next = { ...address, page: 1, response: '', ...changes }
    const query = new URLSearchParams()
    if (next.formId) query.set('form', next.formId)
    if (next.search) query.set('search', next.search)
    if ('from' in next.period) {
      query.set('from', next.period.from)
      query.set('to', next.period.to)
    } else if (next.period.days !== USUAL_DAYS) {
      query.set('days', String(next.period.days))
    }
    if (next.pageSize !== PAGE_SIZES[0]) {
      query.set('pageSize', String(next.pageSize))
    }
    if (next.page > 1) query.set('page', String(next.page))
    if (next.response) query.set('response', next.response)
    router[how](query.size ? `${pathname}?${query}` : pathname)
  }

  return { address, change }
}

/** Responses of one form or of all. Figma: EN-05 (10:15397). */
export function Inbox() {
  return (
    <Suspense>
      <Responses />
    </Suspense>
  )
}

function Responses() {
  const locale = useLocale()
  const text = inboxText(locale)
  const words = listText(locale)
  const router = useRouter()
  const queryClient = useQueryClient()
  const { address, change } = useAddress()
  const { formId, page, pageSize, period, response, search } = address
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const forms = useQuery(formsQuery).data
  const { data, error, isPlaceholderData, refetch } = useQuery(
    submissionsQuery({ formId, period, search }, page, pageSize),
  )
  const [asking, setAsking] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)
  /** Whether going back closes the response, as it was opened from here. */
  const opened = useRef(false)
  const shown = useRef('')

  const rows = data?.submissions ?? []
  const total = data?.total ?? 0
  const custom = 'from' in period
  const usual = !search && !custom && period.days === USUAL_DAYS
  const received = forms
    ?.filter(({ id }) => !formId || id === formId)
    .reduce((sum, { submissionCount }) => sum + submissionCount, 0)

  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  const outside = Boolean(data) && !isPlaceholderData && page > lastPage
  // The form may have been deleted since the address was kept.
  const unknown = Boolean(formId) && forms?.every(({ id }) => id !== formId)
  useEffect(() => {
    if (unknown) change({ formId: '' })
    else if (outside) change({ page: lastPage })
  })

  // On mobile the response takes the place of the list, so the focus follows.
  useEffect(() => {
    if (!response && shown.current) {
      for (const name of ['row', 'card']) {
        const row = document.getElementById(`${name}-${shown.current}`)
        if (row?.offsetParent) row.focus()
      }
    }
    shown.current = response
  }, [response])

  const close = () => {
    if (opened.current) router.back()
    else change({ page })
    opened.current = false
  }
  const press = (id: string) => {
    if (id === response) return close()
    if (!response) opened.current = true
    change({ page, response: id }, response ? 'replace' : 'push')
  }
  const forget = () => {
    opened.current = false
    queryClient.removeQueries({
      queryKey: OVERVIEW_KEY,
      type: 'inactive',
    })
    void queryClient.invalidateQueries({ queryKey: submissionListKey })
    void queryClient.invalidateQueries({ queryKey: formsQuery.queryKey })
    change({ page })
  }

  const download = async (
    reason: ExportReason,
    detail: string,
    signal: AbortSignal,
  ) => {
    const file = await exportSubmissions(
      { formId, period, search },
      reason,
      detail,
      signal,
    )
    await downloadExcel(
      // Some of these cannot be in the name of a file.
      `${file.formName.replace(/[\\/:*?"<>|]/g, ' ')}_${text.title}_${todayAt(timeZone)}`,
      [text.number, text.sent, ...file.columns.map(({ label }) => label)],
      file.submissions.map(({ answers, createdAt, number }) => [
        number,
        timeAt(createdAt, timeZone),
        ...answers.map(({ kind, value }) =>
          typeof value === 'number' ? value : answerText(kind, value, text),
        ),
      ]),
      signal,
    )
    showToast(text.downloaded(file.submissions.length))
  }

  /** Chooses days to start from, ready to be changed. */
  const changeFilters = (values: Record<string, string>) => {
    const today = todayAt(timeZone)
    const next: Partial<Address> = {}
    if ('form' in values) next.formId = values.form
    if ('search' in values) next.search = values.search
    if ('period' in values) {
      next.period =
        values.period !== 'custom'
          ? { days: Number(values.period) || USUAL_DAYS }
          : custom
            ? period
            : { from: daysBefore(today, period.days - 1), to: today }
    }
    change(next)
  }

  const columns = data?.columns ?? []
  const heads: { title: string; width?: string }[] = formId
    ? [
        ...columns.map(({ label }, index) => ({
          // The last one takes what is left.
          width: index === columns.length - 1 ? undefined : '120px',
          title: label,
        })),
        ...(columns.length === 0 ? [{ title: text.answers }] : []),
      ]
    : [{ title: text.form, width: '140px' }, { title: text.answers }]
  const cellsOf = (row: SubmissionRow) => {
    const answers = row.answers.map(
      ({ kind, value }) => answerText(kind, value, text) || '-',
    )
    if (!formId) return [row.formName, answers.join(' · ') || '-']
    return answers.length > 0 ? answers : ['-']
  }

  const excelButton = (
    <Button
      aria-haspopup="dialog"
      disabled={total === 0}
      icon={
        <Flex color={total === 0 ? '$gray400' : '$caption'}>
          <DownloadSimpleIcon aria-hidden="true" size={20} />
        </Flex>
      }
      onClick={() => setAsking(true)}
      variant="secondary"
    >
      {text.download}
    </Button>
  )

  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data && total === 0 && !isPlaceholderData ? (
      received === 0 || (usual && received === undefined) ? (
        <ListMessage icon={<FolderIcon size={24} />} title={text.empty} />
      ) : (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={search ? words.none : text.noneInPeriod}
        >
          {!usual && (
            <Button
              onClick={() =>
                change({ period: { days: USUAL_DAYS }, search: '' })
              }
              variant="secondary"
            >
              {words.clear}
            </Button>
          )}
        </ListMessage>
      )
    ) : null

  return (
    <PageBody
      action={
        formId ? (
          <>
            <Box display={['none', 'block']}>{excelButton}</Box>
            <Box
              display={['block', 'none']}
              selectors={{ '& > button': { px: '13px' } }}
            >
              <Button
                aria-haspopup="dialog"
                aria-label={text.menu}
                onClick={() => setMenuOpen(true)}
                variant="secondary"
              >
                <DotsThreeVerticalIcon aria-hidden="true" size={20} />
              </Button>
            </Box>
            <ActionSheet
              actions={[
                {
                  disabled: total === 0,
                  icon: <DownloadSimpleIcon size={16} />,
                  label: text.download,
                  onSelect: () => setAsking(true),
                },
              ]}
              label={text.menu}
              onClose={() => setMenuOpen(false)}
              open={menuOpen}
            />
          </>
        ) : (
          // Every form has columns of its own, so there is no file of all. The
          // list stays where it is with the button.
          <Box h={['48px', '40px']} />
        )
      }
      item={response ? { onBack: close } : undefined}
      title={text.title}
    >
      <VStack gap={['12px', '16px']}>
        <VStack
          display={[response ? 'none' : 'flex', 'flex']}
          gap={['12px', '16px']}
        >
          <ListTools
            after={
              custom && (
                <PeriodField
                  label={text.period}
                  locale={locale}
                  onChange={(range) => change({ period: range })}
                  range={period}
                  today={todayAt(timeZone)}
                />
              )
            }
            filters={[
              {
                always: true,
                id: 'form',
                label: text.form,
                leading: true,
                options: [
                  { label: text.allForms, value: '' },
                  ...(forms ?? []).map(({ id, name }) => ({
                    label: name,
                    value: id,
                  })),
                ],
                value: formId,
              },
              {
                always: true,
                id: 'period',
                label: text.period,
                options: [
                  ...PRESETS.map((days) => ({
                    label: text.periods[days],
                    value: days === USUAL_DAYS ? '' : String(days),
                  })),
                  { label: text.custom, value: 'custom' },
                ],
                value: custom
                  ? 'custom'
                  : period.days === USUAL_DAYS
                    ? ''
                    : String(period.days),
              },
            ]}
            onChange={changeFilters}
            onSearch={(value) => change({ search: value })}
            placeholder={text.search}
            search={search}
          />
        </VStack>
        <Grid
          alignItems="flex-start"
          columnGap="24px"
          gridTemplateColumns={[
            'minmax(0, 1fr)',
            null,
            response ? 'minmax(0, 1fr) 400px' : 'minmax(0, 1fr)',
          ]}
        >
          <VStack
            display={[response ? 'none' : 'flex', 'flex']}
            gap={['12px', '16px']}
            gridColumn="1"
            gridRow="1"
          >
            {message ? (
              <Box
                bg="$containerBackground"
                border="solid 1px $borderLight"
                borderRadius="12px"
              >
                {message}
              </Box>
            ) : (
              <Box
                aria-busy={!data || isPlaceholderData}
                aria-label={data ? undefined : words.loading}
                opacity={isPlaceholderData ? 0.6 : 1}
              >
                <Box
                  bg="$containerBackground"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  display={['none', 'block']}
                  overflowX="auto"
                >
                  <Box
                    aria-label={text.title}
                    as="table"
                    borderCollapse="collapse"
                    minW="560px"
                    tableLayout="fixed"
                    w="100%"
                  >
                    <thead>
                      <Box as="tr" bg="$gray100" h="48px">
                        <Head width="96px">{text.number}</Head>
                        {heads.map(({ title, width }, index) => (
                          <Head key={index} width={width}>
                            {title}
                          </Head>
                        ))}
                        <Head sorted width="180px">
                          {text.sent}
                        </Head>
                      </Box>
                    </thead>
                    <tbody>
                      {!data &&
                        [0, 1, 2, 3, 4].map((row) => (
                          <Box key={row} as="tr" h="56px">
                            <Box {...cell} as="td" colSpan={heads.length + 2}>
                              <Skeleton height="12px" width="320px" />
                            </Box>
                          </Box>
                        ))}
                      {rows.map((row) => {
                        const open = row.id === response
                        return (
                          <Box
                            key={row.id}
                            _hover={{ bg: open ? '$primaryBg' : '$rowHover' }}
                            as="tr"
                            bg={open ? '$primaryBg' : 'transparent'}
                            cursor="pointer"
                            h="56px"
                            onClick={({
                              currentTarget,
                            }: MouseEvent<HTMLElement>) => {
                              if (!marksText(currentTarget)) press(row.id)
                            }}
                            transition="background-color 160ms"
                          >
                            <Box {...cell} as="td">
                              <Box
                                _focusVisible={{
                                  boxShadow: '0 0 0 2px $primary',
                                  outline: 'none',
                                }}
                                aria-expanded={open}
                                aria-label={text.response(row.number)}
                                as="button"
                                bg="transparent"
                                border="none"
                                borderRadius="4px"
                                color="$text"
                                cursor="pointer"
                                id={`row-${row.id}`}
                                p="0"
                                type="button"
                                typography="body"
                              >
                                #{row.number}
                              </Box>
                            </Box>
                            {cellsOf(row).map((value, index) => (
                              <Box
                                key={index}
                                {...cell}
                                as="td"
                                color="$text"
                                overflow="hidden"
                                textOverflow="ellipsis"
                                title={value}
                                typography="body"
                                whiteSpace="nowrap"
                              >
                                {value}
                              </Box>
                            ))}
                            <Box
                              {...cell}
                              as="td"
                              color="$text"
                              typography="body"
                              whiteSpace="nowrap"
                            >
                              {timeAt(row.createdAt, timeZone)}
                            </Box>
                          </Box>
                        )
                      })}
                    </tbody>
                  </Box>
                </Box>
                <VStack display={['flex', 'none']} gap="12px">
                  {data && (
                    <Text
                      color="$caption"
                      textAlign="right"
                      typography="caption"
                    >
                      {words.total(total)}
                    </Text>
                  )}
                  <VStack as="ul" gap="8px" listStyle="none" m="0" p="0">
                    {!data &&
                      [0, 1, 2, 3].map((card) => (
                        <VStack
                          key={card}
                          as="li"
                          bg="$containerBackground"
                          border="solid 1px $borderLight"
                          borderRadius="12px"
                          gap="12px"
                          p="16px"
                        >
                          <Skeleton height="16px" width="64px" />
                          <Skeleton height="12px" width="100%" />
                        </VStack>
                      ))}
                    {rows.map((row) => {
                      const [first, ...others] = cellsOf(row)
                      return (
                        <li key={row.id}>
                          <VStack
                            _focusVisible={{
                              boxShadow: '0 0 0 2px $primary',
                              outline: 'none',
                            }}
                            as="button"
                            bg="$containerBackground"
                            border="solid 1px $borderLight"
                            borderRadius="12px"
                            cursor="pointer"
                            gap="6px"
                            id={`card-${row.id}`}
                            onClick={() => press(row.id)}
                            p="16px"
                            textAlign="left"
                            type="button"
                            w="100%"
                          >
                            <Text
                              color="$title"
                              overflowWrap="anywhere"
                              typography="body600"
                            >
                              #{row.number}
                              {!formId && ` ${row.formName}`}
                            </Text>
                            <Text
                              color="$caption"
                              overflowWrap="anywhere"
                              typography="caption"
                            >
                              {[
                                ...(formId
                                  ? [
                                      columns[0]
                                        ? `${columns[0].label} ${first}`
                                        : first,
                                    ]
                                  : []),
                                ...others,
                                timeAt(row.createdAt, timeZone),
                              ].join(' · ')}
                            </Text>
                          </VStack>
                        </li>
                      )
                    })}
                  </VStack>
                </VStack>
              </Box>
            )}
            {data && total > 0 && (
              <ListPages
                onChange={(next) => change({ page: next })}
                onPageSize={(size) => change({ pageSize: size })}
                page={page}
                pageSize={pageSize}
                total={total}
              />
            )}
          </VStack>
          {response && (
            <Box
              borderRadius="12px"
              boxShadow={['none', '0 12px 32px $shadow', 'none']}
              gridColumn={['1', null, '2']}
              gridRow="1"
              justifySelf={['stretch', 'end']}
              maxH={['none', 'calc(100dvh - 112px)']}
              overflowY={['visible', 'auto']}
              pos={['static', 'sticky']}
              top="24px"
              w={['100%', '400px']}
              zIndex={1}
            >
              <SubmissionDetail
                key={response}
                id={response}
                onClose={close}
                onGone={forget}
                text={text}
                timeZone={timeZone}
                withForm={!formId}
              />
            </Box>
          )}
        </Grid>
      </VStack>
      {asking && (
        <ExportDialog
          amount={data && !isPlaceholderData ? text.amount(total) : undefined}
          onClose={() => setAsking(false)}
          onExport={download}
        />
      )}
    </PageBody>
  )
}

function Head({
  children,
  sorted = false,
  width,
}: {
  children: string
  /** The newest come first. */
  sorted?: boolean
  width?: string
}) {
  return (
    <Box
      {...cell}
      aria-sort={sorted ? 'descending' : undefined}
      as="th"
      borderColor="$border"
      color="$text"
      overflow="hidden"
      scope="col"
      style={{ width }}
      textOverflow="ellipsis"
      typography="body700"
      whiteSpace="nowrap"
    >
      {sorted ? (
        <Flex alignItems="center" gap="4px">
          {children}
          <Flex color="$link">
            <ArrowDownIcon aria-hidden="true" size={16} />
          </Flex>
        </Flex>
      ) : (
        children
      )}
    </Box>
  )
}
