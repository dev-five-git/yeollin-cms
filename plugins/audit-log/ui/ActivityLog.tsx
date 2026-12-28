'use client'

import { Box, Flex, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ClockCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ClockCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Suspense, useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { ExportDialog } from '@/components/common/ExportDialog'
import { usePlugins } from '@/components/layout/build-context'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { momentAt, todayAt } from '@/lib/days'
import { downloadExcel } from '@/lib/excel'
import type { ExportReason } from '@/lib/export-reason'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { actionsOf } from './actions'
import { activityText } from './activity-text'
import { ActivityDetail } from './ActivityDetail'
import { ActivityTabs } from './ActivityTabs'
import { ActivityTools } from './ActivityTools'
import {
  auditListKey,
  auditQuery,
  type AuditRecord,
  exportRecords,
} from './api'
import { browserOf, describe, personWith, whoDid } from './describe'
import { RecordRows } from './RecordRows'
import { type Address, useConditions } from './use-conditions'

/** Who signed in, used personal data, or changed something. Figma: SE-03 (10:18848). */
export function ActivityLog() {
  return (
    <Suspense>
      <Records />
    </Suspense>
  )
}

/** The same day some years ago, which is the oldest that has records. */
function yearsBefore(date: string, years: number) {
  const day = new Date(date)
  day.setUTCFullYear(day.getUTCFullYear() - years)
  return day.toISOString().slice(0, 10)
}

function Records() {
  const locale = useLocale()
  const text = activityText(locale)
  const words = listText(locale)
  const plugins = usePlugins()
  const client = useQueryClient()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const today = todayAt(timeZone)
  const { address, change, clear, usual } = useConditions(today)
  const { page, pageSize, ...conditions } = address
  const { action, actor, kind } = conditions
  const { data, error, isPlaceholderData, refetch } = useQuery(
    auditQuery(conditions, page, pageSize),
  )
  const [asking, setAsking] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)
  const [open, setOpen] = useState<AuditRecord>()
  // Rows of another kind would stand under the wrong heads.
  const [shownKind, setShownKind] = useState(kind)
  if (data && !isPlaceholderData && shownKind !== kind) setShownKind(kind)
  const shown = shownKind === kind ? data : undefined

  const people = data?.people ?? {}
  const total = shown?.total ?? 0
  const years =
    data && (kind === 'change' ? data.changeYears : data.accessYears)

  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  const outside = Boolean(shown) && !isPlaceholderData && page > lastPage
  useEffect(() => {
    if (outside) change({ page: lastPage })
  })

  const download = async (
    reason: ExportReason,
    detail: string,
    signal: AbortSignal,
  ) => {
    const file = await exportRecords(conditions, reason, detail, signal)
    const visits = kind === 'access'
    await downloadExcel(
      `${text.title}_${text.kinds[kind]}_${todayAt(timeZone)}`,
      [
        text.time,
        text.name,
        text.username,
        visits ? text.result : text.action,
        ...(visits
          ? [text.browser]
          : [text.target, kind === 'personal' ? text.reason : text.changes]),
        text.address,
      ],
      file.events.map((record) => {
        const { by, short, target } = describe(record, {
          locale,
          people: file.people,
          plugins,
          timeZone,
        })
        return [
          momentAt(record.createdAt, timeZone),
          record.actor
            ? (file.people[record.actor] ?? '')
            : whoDid({ ...record, kind }, file.people, locale, by),
          record.actor ?? '',
          record.action ? text.actions[record.action] : text.other,
          ...(visits ? [browserOf(record, locale)] : [target, short]),
          record.address ?? '',
        ]
      }),
      signal,
    )
    showToast(text.downloaded(file.events.length))
    // The download is on record now.
    void client.invalidateQueries({ queryKey: auditListKey })
  }

  const names = Object.keys(people)
    .map((username) => ({
      label: personWith(username, people, locale),
      value: username,
    }))
    .sort((a, b) => a.label.localeCompare(b.label, locale))
  const filters = [
    {
      id: 'actor',
      label: text.person,
      options: [
        { label: text.allPeople, value: '' },
        ...names,
        // Someone whose account and name are forgotten by now.
        ...(actor && !(actor in people)
          ? [{ label: actor, value: actor }]
          : []),
      ],
      value: actor,
    },
    {
      id: 'action',
      label: kind === 'access' ? text.result : text.action,
      options: [
        {
          label: kind === 'access' ? text.allResults : text.allActions,
          value: '',
        },
        ...actionsOf(kind).map((value) => ({
          label: text.actions[value],
          value,
        })),
      ],
      value: action,
    },
  ]

  const message =
    error && !shown ? (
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
    ) : shown && total === 0 && !isPlaceholderData ? (
      usual ? (
        <ListMessage
          icon={<ClockCounterClockwiseIcon size={24} />}
          title={text.empty}
        />
      ) : (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button onClick={clear} variant="secondary">
            {words.clear}
          </Button>
        </ListMessage>
      )
    ) : null

  return (
    <PageBody
      action={
        <>
          <Box display={['none', 'block']}>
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
          </Box>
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
      }
      tab={text.kinds[kind]}
      title={text.title}
    >
      {/* Closer to the title than what other pages start with. */}
      <Box mt={['0', '-8px']}>
        <ActivityTabs
          onChange={(next) => change({ action: '', kind: next, search: '' })}
          text={text}
          value={kind}
          years={years}
        >
          <VStack gap="16px">
            <ActivityTools
              key={kind}
              conditions={conditions}
              filters={filters}
              oldest={years ? yearsBefore(today, years) : undefined}
              onChange={(changes) => change(changes as Partial<Address>)}
              onClear={clear}
              text={text}
              today={today}
              total={shown?.total}
              usual={usual}
            />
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
                aria-busy={!shown || isPlaceholderData}
                aria-label={shown ? undefined : words.loading}
                opacity={shown && isPlaceholderData ? 0.6 : 1}
              >
                <RecordRows
                  kind={kind}
                  onOpen={setOpen}
                  people={people}
                  records={shown?.events}
                  timeZone={timeZone}
                />
              </Box>
            )}
            {total > 0 && (
              <ListPages
                onChange={(next) => change({ page: next })}
                onPageSize={(size) => change({ pageSize: size })}
                page={page}
                pageSize={pageSize}
                total={total}
              />
            )}
          </VStack>
        </ActivityTabs>
      </Box>
      {open && (
        <ActivityDetail
          kind={kind}
          onClose={() => setOpen(undefined)}
          people={people}
          record={open}
          timeZone={timeZone}
        />
      )}
      {asking && (
        <ExportDialog
          amount={
            shown && !isPlaceholderData ? text.amounts[kind](total) : undefined
          }
          note={text.exportNote}
          onClose={() => setAsking(false)}
          onExport={download}
        />
      )}
    </PageBody>
  )
}
