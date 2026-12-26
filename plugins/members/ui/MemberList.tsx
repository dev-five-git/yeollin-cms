'use client'

import { Box, Flex } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { UploadSimpleIcon } from '@phosphor-icons/react/dist/ssr/UploadSimple'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { ExportDialog } from '@/components/common/ExportDialog'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { SelectionBar } from '@/components/list/SelectionBar'
import { useSelection } from '@/components/list/use-selection'
import { todayAt } from '@/lib/days'
import { downloadExcel } from '@/lib/excel'
import type { ExportReason } from '@/lib/export-reason'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  exportMembers,
  type LoginKind,
  LOGINS,
  type MemberConditions,
  type MemberRow,
  membersKey,
  membersQuery,
  type MemberStatus,
} from './api'
import { ChangeKind } from './ChangeKind'
import { ImportDialog } from './ImportDialog'
import { fileOf } from './member-file'
import { MemberRows } from './MemberRows'
import { membersText } from './members-text'
import { RestrictDialog } from './RestrictDialog'
import { useConditions } from './use-conditions'

const NOBODY: MemberRow[] = []

/** Everyone who has joined, to look for someone. Figma: MB-01 (36:28902 and 124:179478). */
export function MemberList({
  onSearch,
  search,
}: {
  onSearch: (search: string) => void
  search: string
}) {
  const locale = useLocale()
  const text = membersText(locale)
  const client = useQueryClient()
  const { address, change } = useConditions()
  const { page, pageSize, ...others } = address
  const conditions: MemberConditions = { ...others, search }
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, error, isPlaceholderData, refetch } = useQuery(
    membersQuery(conditions, page, pageSize),
  )
  const selection = useSelection(data?.members ?? NOBODY, refetch)
  const [asking, setAsking] = useState<
    'export' | 'import' | 'kind' | 'restrict'
  >()
  const [menuOpen, setMenuOpen] = useState(false)

  const total = data?.total ?? 0
  const { kinds = [], services = false, usernames = 'chosen' } = data ?? {}
  const left = others.status === 'left'
  const { chosen } = selection
  const restrictable = chosen.filter(({ status }) => status === 'active')

  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  const beyond = Boolean(data) && !isPlaceholderData && page > lastPage
  // The kind may have been deleted since the address was kept.
  const unknown =
    Boolean(others.kindId && data) &&
    kinds.every(({ id }) => id !== others.kindId)
  useEffect(() => {
    if (unknown) change({ kindId: '' })
    else if (beyond) change({ page: lastPage })
  })

  const reload = () => client.invalidateQueries({ queryKey: membersKey })
  const look = (value: string) => {
    if (value === search) return
    onSearch(value)
    change({})
  }
  const filter = ({ search: words, ...values }: Record<string, string>) => {
    if (words !== undefined) onSearch(words)
    const next = { ...values }
    if ('kind' in next) {
      next.kindId = next.kind
      delete next.kind
    }
    change(next)
  }
  const done = async (message: string) => {
    setAsking(undefined)
    selection.clear()
    showToast(message)
    await reload()
  }

  const download = async (
    reason: ExportReason,
    detail: string,
    signal: AbortSignal,
  ) => {
    const file = await exportMembers(conditions, reason, detail)
    signal.throwIfAborted()
    const { heads, rows } = fileOf(file, { left, text, timeZone })
    await downloadExcel(
      `${text.title}_${todayAt(timeZone)}`,
      heads,
      rows,
      signal,
    )
    showToast(text.downloaded(file.members.length))
  }

  const statuses: MemberStatus[] = [
    'active',
    'restricted',
    ...(data?.anyLeft || left ? (['left'] as const) : []),
  ]
  const loginName = (login: LoginKind) =>
    login === 'password' ? text.passwordOf[usernames] : text.logins[login]
  const filters = [
    {
      id: 'status',
      label: text.status,
      options: [
        { label: text.everyone, value: '' },
        ...statuses.map((value) => ({ label: text.statuses[value], value })),
      ],
      value: others.status,
    },
    ...(services || others.login
      ? [
          {
            id: 'login',
            label: text.login,
            options: [
              { label: text.everyLogin, value: '' },
              ...LOGINS.map((value) => ({ label: loginName(value), value })),
            ],
            value: others.login,
          },
        ]
      : []),
    ...(kinds.length > 1
      ? [
          {
            id: 'kind',
            label: text.kind,
            options: [
              { label: text.everyKind, value: '' },
              ...kinds.map(({ id, name }) => ({ label: name, value: id })),
            ],
            value: others.kindId,
          },
        ]
      : []),
  ]
  const nothing = total === 0
  const addButton = (
    <Button
      aria-haspopup="dialog"
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => setAsking('import')}
    >
      {text.add}
    </Button>
  )

  return (
    <PageBody
      action={
        <>
          <Flex display={['none', 'flex']} gap="16px">
            <Button
              aria-haspopup="dialog"
              icon={
                <Flex color="$caption">
                  <UploadSimpleIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => setAsking('import')}
              variant="secondary"
            >
              {text.add}
            </Button>
            <Button
              aria-haspopup="dialog"
              disabled={nothing}
              icon={
                <Flex color={nothing ? '$gray400' : '$caption'}>
                  <DownloadSimpleIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => setAsking('export')}
              variant="secondary"
            >
              {text.download}
            </Button>
          </Flex>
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
                icon: <UploadSimpleIcon size={16} />,
                label: text.add,
                onSelect: () => setAsking('import'),
              },
              {
                disabled: nothing,
                icon: <DownloadSimpleIcon size={16} />,
                label: text.download,
                onSelect: () => setAsking('export'),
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
          days={{
            ...text.days,
            from: others.from,
            to: others.to,
            today: todayAt(timeZone),
          }}
          filters={filters}
          onChange={filter}
          onSearch={look}
          placeholder={text.search}
          search={search}
        />
        <MemberRows
          data={data}
          empty={
            <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
              {addButton}
            </ListMessage>
          }
          failed={Boolean(error)}
          filtered={
            Boolean(data?.any) ||
            Object.values(conditions).some((value) => value !== '')
          }
          left={left}
          onClear={() =>
            filter({
              from: '',
              kindId: '',
              login: '',
              search: '',
              status: '',
              to: '',
            })
          }
          onRetry={() => void refetch()}
          selection={left ? undefined : selection}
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
      {chosen.length > 0 && !left && (
        <SelectionBar count={chosen.length} onClear={selection.clear}>
          {kinds.length > 1 && (
            <Button onClick={() => setAsking('kind')} variant="secondary">
              {text.changeKind.title}
            </Button>
          )}
          <Button
            disabled={restrictable.length === 0}
            onClick={() => setAsking('restrict')}
            variant="secondary"
          >
            {text.restrict.label}
          </Button>
        </SelectionBar>
      )}
      {asking === 'export' && (
        <ExportDialog
          amount={data && !isPlaceholderData ? text.amount(total) : undefined}
          note={text.exportNote}
          onClose={() => setAsking(undefined)}
          onExport={download}
        />
      )}
      {asking === 'import' && (
        <ImportDialog
          onClose={() => setAsking(undefined)}
          onRegistered={() => void reload()}
        />
      )}
      {asking === 'kind' && (
        <ChangeKind
          ids={chosen.map(({ id }) => id)}
          kinds={kinds}
          onClose={() => setAsking(undefined)}
          onDone={(changed, skipped) =>
            void done(text.changeKind.changed(changed, skipped))
          }
          text={text}
        />
      )}
      {asking === 'restrict' && (
        <RestrictDialog
          ids={chosen.map(({ id }) => id)}
          note={
            chosen.length > restrictable.length
              ? text.restrict.skipped(
                  chosen.length,
                  chosen.length - restrictable.length,
                )
              : undefined
          }
          onClose={() => setAsking(undefined)}
          onDone={(count, skipped) =>
            void done(text.restrict.doneMany(count, skipped))
          }
          text={text}
          title={text.restrict.titleOf(restrictable.length)}
        />
      )}
    </PageBody>
  )
}
