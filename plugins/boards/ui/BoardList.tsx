'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FormRow } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { Switch } from '@/components/common/Switch'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListTools } from '@/components/list/ListTools'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { hiddenMenusQuery, showInMenu } from '@/lib/plugins'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type Board,
  BoardError,
  boardsQuery,
  changeBoard,
  deleteBoard,
  moveBoard,
} from './api'
import { BoardRows } from './BoardRows'
import { boardsText } from './boards-text'
import { DeleteBoard } from './DeleteBoard'
import { postsAddress } from './posts-api'

const PLUGIN = 'boards'

/** Boards in the order of the menu. What people change here is saved at once. Figma: CT-01 (10:27077). */
export function BoardList({ path }: { path: string }) {
  const locale = useLocale()
  const text = boardsText(locale)
  const client = useQueryClient()
  const router = useRouter()
  const owner = useQuery(siteQuery).data?.defaultLocale ?? 'ko'
  const { data: boards, error, refetch } = useQuery(boardsQuery)
  const { data: hidden } = useQuery(hiddenMenusQuery)
  const [search, setSearch] = useState('')
  const [visibility, setVisibility] = useState('')
  const [deleting, setDeleting] = useState<Board | null>(null)
  const [busy, setBusy] = useState(false)

  const called = (board: Board) => nameOf(board.names, locale, owner)
  const wanted = search.trim().toLowerCase()
  const shown = boards?.filter(
    (board) =>
      (!visibility || board.public === (visibility === 'public')) &&
      Object.values(board.names).some((name) =>
        name.toLowerCase().includes(wanted),
      ),
  )

  const show = (next: Board[]) =>
    client.setQueryData(boardsQuery.queryKey, next)

  /** Shows a change at once, and takes it back if the server refuses it. */
  const save = async (next: Board[], send: () => Promise<unknown>) => {
    await client.cancelQueries({ queryKey: boardsQuery.queryKey })
    show(next)
    try {
      await send()
    } catch (cause) {
      if (cause instanceof BoardError && cause.status === 404) {
        showToast(text.gone, 'info')
      } else showToast(text.saveFailed, 'error')
      await refetch()
    }
  }

  const move = (board: Board, by: -1 | 1) => {
    if (!boards || !shown) return
    const neighbor = shown[shown.indexOf(board) + by]
    if (!neighbor) return
    const others = boards.filter((other) => other !== board)
    // Right above or below the one that people see next to it.
    const place = others.indexOf(neighbor) + (by > 0 ? 1 : 0)
    const after = others[place - 1]?.id ?? null
    void save(others.toSpliced(place, 0, board), () =>
      moveBoard(board.id, after),
    )
  }

  const showBoard = (board: Board, inMenu: boolean) =>
    void save(
      (boards ?? []).map((other) =>
        other === board ? { ...board, inMenu } : other,
      ),
      () => changeBoard(board.id, { inMenu }),
    )

  const showGroup = async (inMenu: boolean) => {
    if (!hidden) return
    const rest = hidden.filter((name) => name !== PLUGIN)
    client.setQueryData(
      hiddenMenusQuery.queryKey,
      inMenu ? rest : [...rest, PLUGIN],
    )
    try {
      client.setQueryData(
        hiddenMenusQuery.queryKey,
        await showInMenu(PLUGIN, inMenu),
      )
    } catch {
      client.setQueryData(hiddenMenusQuery.queryKey, hidden)
      showToast(text.saveFailed, 'error')
    }
  }

  const remove = async () => {
    if (!deleting || busy) return
    setBusy(true)
    try {
      await deleteBoard(deleting.id).catch((cause: unknown) => {
        // Someone else was faster.
        if (!(cause instanceof BoardError && cause.status === 404)) throw cause
      })
      await refetch()
      showToast(text.deleted)
    } catch {
      showToast(text.deleteFailed, 'error')
    }
    setBusy(false)
    setDeleting(null)
  }

  const clear = () => {
    setSearch('')
    setVisibility('')
  }
  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => router.push(`${path}?edit=new`)}
    >
      {text.new}
    </Button>
  )
  const grouped = !hidden?.includes(PLUGIN)

  const message =
    error && !boards ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={text.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {text.retry}
        </Button>
      </ListMessage>
    ) : boards?.length === 0 ? (
      <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
        {addButton}
      </ListMessage>
    ) : shown?.length === 0 ? (
      <ListMessage icon={<MagnifyingGlassIcon size={24} />} title={text.none}>
        <Button onClick={clear} variant="secondary">
          {text.clear}
        </Button>
      </ListMessage>
    ) : null

  return (
    <PageBody
      action={addButton}
      back={{ href: '/settings/plugins', label: text.backToPlugins }}
      title={text.title}
    >
      <Card title={text.menu.title}>
        <InfoTable>
          <FormRow
            group="switch"
            help={text.menu.help}
            id="boards-in-menu"
            label={text.menu.label}
            tight
          >
            <Switch
              checked={grouped}
              disabled={!hidden}
              label={text.menu.label}
              onChange={(inMenu) => void showGroup(inMenu)}
            >
              {grouped ? text.on : text.off}
            </Switch>
          </FormRow>
        </InfoTable>
      </Card>
      <VStack as="section" gap="16px">
        <Text as="h2" color="$title" m="0" typography="h3">
          {text.list}
        </Text>
        {boards?.length !== 0 && (
          <Box mt={['0', '8px']}>
            <ListTools
              filters={[
                {
                  id: 'visibility',
                  label: text.visibility.label,
                  options: [
                    { label: text.visibility.all, value: '' },
                    { label: text.public, value: 'public' },
                    { label: text.private, value: 'private' },
                  ],
                  value: visibility,
                },
              ]}
              onChange={(values) => {
                if ('search' in values) setSearch(values.search)
                if ('visibility' in values) setVisibility(values.visibility)
              }}
              onSearch={setSearch}
              placeholder={text.search}
              search={search}
            />
          </Box>
        )}
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {text.orderHelp}
        </Text>
        {Boolean(shown?.length) && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            <Text color="$caption" typography="caption">
              {text.total(shown?.length ?? 0)}
            </Text>
          </Flex>
        )}
        {message ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            {message}
          </Box>
        ) : (
          <BoardRows
            addressOf={(board) => `${path}?edit=${board.id}`}
            called={called}
            onDelete={setDeleting}
            onMove={move}
            onOpen={(board) => router.push(`${path}?edit=${board.id}`)}
            onOpenPosts={(board) => router.push(postsAddress(board.slug))}
            onShow={showBoard}
            rows={shown}
            text={text}
          />
        )}
        {Boolean(shown?.length) && (
          <Text
            color="$caption"
            display={['none', 'block']}
            typography="caption"
          >
            {text.total(shown?.length ?? 0)}
          </Text>
        )}
      </VStack>
      {deleting && (
        <DeleteBoard
          board={deleting}
          busy={busy}
          name={called(deleting)}
          onClose={() => setDeleting(null)}
          onConfirm={() => void remove()}
          text={text}
        />
      )}
    </PageBody>
  )
}
