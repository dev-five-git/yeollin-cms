'use client'

import { Box, Flex } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { ExportDialog } from '@/components/common/ExportDialog'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import { SideScroll } from '@/components/common/SideScroll'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { todayAt } from '@/lib/days'
import { downloadExcel } from '@/lib/excel'
import type { ExportReason } from '@/lib/export-reason'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  exportInquiries,
  inquiriesQuery,
  type InquiryConditions,
  STATES,
} from './api'
import { inquiriesText } from './inquiries-text'
import { InquiryRows } from './InquiryRows'
import { ME, NOBODY, useConditions } from './use-conditions'
import { fileOf, personOptions } from './words'

/** What visitors have asked, the latest first. Figma: EN-01 (10:34613 and 124:181334). */
export function InquiryList({
  onSearch,
  search,
}: {
  onSearch: (search: string) => void
  search: string
}) {
  const locale = useLocale()
  const text = inquiriesText(locale)
  const me = useCurrentUser()?.username
  const { address, change } = useConditions()
  const { assignee, from, member, page, pageSize, state, to } = address
  const conditions: InquiryConditions = {
    assignee:
      assignee === ME ? (me ?? '') : assignee === NOBODY ? '' : assignee,
    from,
    memberId: member,
    search,
    state,
    to,
    unassigned: assignee === NOBODY,
  }
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, error, isPlaceholderData, refetch } = useQuery({
    ...inquiriesQuery(conditions, page, pageSize),
    // Without the name it would ask for the inquiries of everyone.
    enabled: assignee !== ME || Boolean(me),
  })
  const [asking, setAsking] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)

  const total = data?.total ?? 0
  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  const beyond = Boolean(data) && !isPlaceholderData && page > lastPage
  // The account may have been deleted since the address was kept.
  const unknown =
    Boolean(data && assignee) &&
    ![ME, NOBODY, ...(data?.assignees ?? [])].includes(assignee)
  const nobody = Boolean(data && member && !isPlaceholderData && !data.member)
  useEffect(() => {
    if (nobody) change({ member: '' })
    else if (unknown) change({ assignee: '' })
    else if (beyond) change({ page: lastPage })
  })

  const look = (value: string) => {
    if (value === search) return
    onSearch(value)
    change({})
  }
  const filter = ({ search: words, ...values }: Record<string, string>) => {
    if (words !== undefined) onSearch(words)
    change(values)
  }

  const download = async (
    reason: ExportReason,
    detail: string,
    signal: AbortSignal,
  ) => {
    const file = await exportInquiries(conditions, reason, detail)
    signal.throwIfAborted()
    const { heads, rows } = fileOf(file, text, timeZone)
    await downloadExcel(
      `${text.fileName}_${todayAt(timeZone)}`,
      heads,
      rows,
      signal,
    )
    showToast(text.downloaded(file.inquiries.length))
  }

  const nothing = total === 0
  return (
    <PageBody
      action={
        <>
          <Box display={['none', 'block']}>
            <Button
              aria-haspopup="dialog"
              disabled={nothing}
              icon={
                <Flex color={nothing ? '$gray400' : '$caption'}>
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
                disabled: nothing,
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
      title={text.title}
    >
      <Flex flexDirection="column" gap={['12px', '16px']}>
        <ListTools
          before={
            <SideScroll count={STATES.length} value={state}>
              <SegmentedControl
                label={text.columns.state}
                onChange={(next) => change({ state: next })}
                options={[
                  { label: text.everyState, value: '' as const },
                  ...STATES.map((value) => ({
                    label: text.states[value],
                    value,
                  })),
                ]}
                outlined
                value={state}
              />
            </SideScroll>
          }
          days={{ ...text.days, from, to, today: todayAt(timeZone) }}
          filters={[
            {
              id: 'assignee',
              label: text.columns.assignee,
              options: [
                { label: text.everyone, value: '' },
                { label: text.me, value: ME },
                { label: text.nobody, value: NOBODY },
                ...personOptions(
                  data?.assignees ?? [],
                  data?.people ?? {},
                ).filter(({ value }) => value !== me),
              ],
              value: assignee,
            },
            // From the page about a member, and only to look at everyone again.
            ...(member
              ? [
                  {
                    id: 'member',
                    label: text.member,
                    options: [
                      { label: text.everyMember, value: '' },
                      {
                        label: text.ofMember(data?.member?.name ?? ''),
                        value: member,
                      },
                    ],
                    value: member,
                  },
                ]
              : []),
          ]}
          onChange={filter}
          onSearch={look}
          placeholder={text.search}
          search={search}
        />
        <InquiryRows
          data={data}
          empty={
            <ListMessage icon={<FolderIcon size={24} />} title={text.empty} />
          }
          failed={Boolean(error)}
          filtered={Boolean(data?.any)}
          onClear={() => {
            onSearch('')
            change({ assignee: '', from: '', member: '', state: '', to: '' })
          }}
          onRetry={() => void refetch()}
          stale={isPlaceholderData}
          text={text}
          timeZone={timeZone}
        />
        {data && total > 0 && (
          <ListPages
            onChange={(next) => change({ page: next })}
            onPageSize={(size) => change({ pageSize: size })}
            page={page}
            pageSize={pageSize}
            total={total}
            totalText={text.total(total)}
          />
        )}
      </Flex>
      {asking && (
        <ExportDialog
          amount={data && !isPlaceholderData ? text.amount(total) : undefined}
          note={text.exportNote}
          onClose={() => setAsking(false)}
          onExport={download}
        />
      )}
    </PageBody>
  )
}
