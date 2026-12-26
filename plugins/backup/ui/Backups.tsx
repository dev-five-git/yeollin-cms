'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useEffectEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import { ExportDialog } from '@/components/common/ExportDialog'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { timeAt } from '@/lib/days'
import { focusAt } from '@/lib/focus'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type Backup,
  backupsQuery,
  type DownloadReason,
  request,
  type RoomNeeded,
} from './api'
import { type BackupText, backupText } from './backup-text'
import { BackupAlerts } from './BackupAlerts'
import { BackupRows } from './BackupRows'
import { DeleteDialog } from './DeleteDialog'
import { NoRoomDialog } from './NoRoomDialog'
import { refusalOf } from './refusal'
import { RestoreDialog } from './RestoreDialog'
import { RestoringDialog } from './RestoringDialog'
import { ScheduleCard } from './ScheduleCard'
import { ScheduleDialog } from './ScheduleDialog'
import { sizeOf } from './size'

type Open =
  | { backup: Backup; name: 'delete' | 'download' | 'restore' | 'restoring' }
  | { name: 'noRoom'; room: RoomNeeded }
  | { name: 'schedule' }

/** Says once what came of a backup that the server has made by itself. */
function Outcome({
  hasNew = false,
  onTold,
  text: { make },
}: {
  hasNew?: boolean
  onTold: () => void
  text: BackupText
}) {
  const tell = useEffectEvent(() => {
    if (hasNew) showToast(make.done)
    else showToast(make.failed, 'error')
    onTold()
  })
  useEffect(() => tell(), [])
  return null
}

/** Backups of the site, and going back to one. Figma: SY-04 (10:37956). */
export function Backups() {
  const locale = useLocale()
  const text = backupText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, error } = useQuery(backupsQuery)
  const [open, setOpen] = useState<Open>()
  const [starting, setStarting] = useState(false)
  /** Those that were there before the one that the server makes now. */
  const [before, setBefore] = useState<string[]>()
  const [page, setPage] = useState(1)
  const [pageSize, setPageSize] = useState(PAGE_SIZES[0])

  const time = (moment: string) => timeAt(moment, timeZone)
  const reload = () =>
    client.invalidateQueries({ queryKey: backupsQuery.queryKey })
  const close = () => setOpen(undefined)

  const ids = data?.backups.map(({ id }) => id)
  const making = data?.work === 'making'
  // Someone else may have begun, or this page a moment ago.
  if (making && !before && ids) setBefore(ids)
  const isOver = Boolean(before && data && !data.work)
  const hasNew = ids?.some((id) => !before?.includes(id))

  const refused =
    data && data.folder.state !== 'ready'
      ? text.folder[data.folder.state].off
      : undefined
  const make = async () => {
    if (refused) return showToast(refused, 'error')
    if (starting || !ids) return
    setStarting(true)
    try {
      const { room } = await request<{ room: null | RoomNeeded }>('', 'POST')
      if (room) setOpen({ name: 'noRoom', room })
      await reload()
      // Only now, or it would seem to be over before it has begun.
      if (!room) setBefore(ids)
    } catch (cause) {
      showToast(refusalOf(cause, text) ?? text.make.failed, 'error')
      void reload()
    } finally {
      setStarting(false)
    }
  }

  const download = async (
    { id, madeAt }: Backup,
    reason: DownloadReason,
    reasonDetail: string,
    signal: AbortSignal,
  ) => {
    const { address } = await request<{ address: string }>(
      `/downloads/${id}`,
      'POST',
      { reason, reasonDetail },
    )
    signal.throwIfAborted()
    // The browser saves it while it comes, as it may be larger than what fits into a page.
    const link = document.createElement('a')
    link.href = address
    link.download = `yeollin-backup-${time(madeAt).replace(' ', '-').replace(':', '')}.tar`
    link.click()
  }

  const total = data?.backups.length ?? 0
  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  if (data && page > lastPage) setPage(lastPage)
  const rows = data?.backups.slice((page - 1) * pageSize, page * pageSize)
  const isBusy = Boolean(data?.work) || starting
  const failed = error && !data

  const retry = (
    <Button
      icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
      onClick={() => void reload()}
      variant="secondary"
    >
      {words.retry}
    </Button>
  )
  const message = failed ? (
    <ListMessage
      failed
      icon={<WifiSlashIcon size={24} />}
      title={text.list.notLoaded}
    >
      {retry}
    </ListMessage>
  ) : data && total === 0 ? (
    <ListMessage
      icon={<FolderIcon size={24} />}
      title={data.folder.isReadable ? text.empty : text.list.notLoaded}
      titleId="backup-empty"
    />
  ) : undefined

  return (
    <PageBody
      action={
        <Button
          aria-busy={making || starting}
          aria-disabled={refused ? true : undefined}
          disabled={!data || isBusy}
          icon={<DownloadSimpleIcon aria-hidden="true" size={20} />}
          onClick={() => void make()}
        >
          {making || starting ? text.make.making : text.make.label}
        </Button>
      }
      narrow
      title={text.title}
    >
      {isOver && (
        <Outcome
          hasNew={hasNew}
          onTold={() => setBefore(undefined)}
          text={text}
        />
      )}
      {data && <BackupAlerts data={data} text={text} time={time} />}
      <ScheduleCard
        data={data}
        onChange={() => setOpen({ name: 'schedule' })}
        text={text}
        time={time}
      />
      <VStack
        as="section"
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        gap="12px"
        p={['16px', '24px']}
      >
        <Text as="h2" color="$title" m="0" typography="h3">
          {text.list.title}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {[
            text.list.kept(
              data?.settings.automatic === false
                ? undefined
                : (data?.settings.keep ?? 14),
            ),
            text.list.place[data?.folder.isApart ? 'apart' : 'same'],
            text.list.restored,
          ].join(' ')}
        </Text>
        {total > 0 && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            <Text color="$caption" typography="caption">
              {text.list.total(total)}
            </Text>
          </Flex>
        )}
        <BackupRows
          busy={isBusy}
          canRestore={data?.canRestore ?? true}
          message={message}
          onOpen={(name, backup) => setOpen({ backup, name })}
          refused={refused}
          rows={rows}
          text={text}
          time={time}
        />
        {total > 0 && (
          <ListPages
            onChange={setPage}
            onPageSize={(size) => {
              setPageSize(size)
              setPage(1)
            }}
            page={page}
            pageSize={pageSize}
            total={total}
            totalText={text.list.total(total)}
          />
        )}
      </VStack>

      {open?.name === 'schedule' && data && (
        <ScheduleDialog
          onClose={close}
          onSaved={() => {
            showToast(text.schedule.saved)
            void reload()
          }}
          settings={data.settings}
          text={text}
        />
      )}
      {open?.name === 'noRoom' && (
        <NoRoomDialog
          onClose={close}
          room={open.room}
          text={text}
          title={text.make.noRoom}
        />
      )}
      {open?.name === 'delete' && (
        <DeleteDialog
          aftermath={data?.aftermaths.find(
            ({ backup }) => backup === open.backup.id,
          )}
          backup={open.backup}
          isLast={total === 1}
          onClose={() => {
            close()
            // Nobody may be able to write to the folder, which the page does not know yet.
            void reload()
          }}
          onDeleted={(isNew) => {
            if (isNew) showToast(text.delete.done)
            const index = rows?.findIndex(({ id }) => id === open.backup.id)
            void reload().then(() =>
              focusAt('[data-delete]', index ?? 0, '#backup-empty'),
            )
          }}
          text={text}
          time={time}
        />
      )}
      {open?.name === 'download' && (
        <ExportDialog
          amount={text.download.amount(
            time(open.backup.madeAt),
            sizeOf(open.backup.size),
          )}
          note={text.download.note}
          onClose={close}
          onExport={(reason, detail, signal) =>
            download(open.backup, reason, detail, signal)
          }
          reasons={text.download.reasons}
        />
      )}
      {open?.name === 'restore' && (
        <RestoreDialog
          backup={open.backup}
          isApart={data?.folder.isApart ?? false}
          onBegun={() => setOpen({ backup: open.backup, name: 'restoring' })}
          onClose={() => {
            close()
            // It may be damaged, which the list does not know yet.
            void reload()
          }}
          text={text}
          time={time}
        />
      )}
      {open?.name === 'restoring' && (
        <RestoringDialog
          onFailed={() => {
            close()
            void reload()
          }}
          text={text}
          time={time(open.backup.madeAt)}
        />
      )}
    </PageBody>
  )
}
