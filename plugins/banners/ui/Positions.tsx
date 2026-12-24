'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import type { SheetAction } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { MenuCard } from '@/components/settings/MenuCard'
import { useInMenu } from '@/components/settings/use-in-menu'
import { ContentRequestError } from '@/lib/content'
import { beside, focusFirst } from '@/lib/focus'
import { useLocale } from '@/lib/locale'
import { hiddenMenusQuery, showInMenu } from '@/lib/plugins'
import { showToast } from '@/lib/toast'

import {
  BANNERS_PATH,
  bannersKey,
  type Position,
  positionsQuery,
  request,
} from './api'
import { bannersText } from './banners-text'
import { KeptPosition, PositionDialog } from './PositionDialogs'

const PLUGIN = 'banners'
const LOADING_ROWS = [0, 1, 2]

/** Where the site shows banners. What people change here is saved at once. Figma: CT-16 (263:84779). */
export function Positions() {
  const text = bannersText(useLocale())
  const words = text.positions
  const client = useQueryClient()
  const router = useRouter()
  const inMenu = useInMenu(PLUGIN)
  const { data: positions, error, refetch } = useQuery(positionsQuery)
  const [asking, setAsking] = useState<
    | { position: Position; what: 'delete' | 'kept' | 'rename' }
    | { what: 'add' }
    | null
  >(null)
  const [busy, setBusy] = useState(false)

  const close = () => setAsking(null)
  const reload = () => client.invalidateQueries({ queryKey: bannersKey })

  const move = async (position: Position, by: -1 | 1) => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/positions/${position.id}/move`, 'POST', { up: by < 0 })
    } catch {
      showToast(text.saveFailed, 'error')
    }
    await reload()
    setBusy(false)
  }

  const showPlugin = async (shown: boolean) => {
    const before = client.getQueryData(hiddenMenusQuery.queryKey)
    const rest = (before ?? []).filter((name) => name !== PLUGIN)
    client.setQueryData(
      hiddenMenusQuery.queryKey,
      shown ? rest : [...rest, PLUGIN],
    )
    try {
      client.setQueryData(
        hiddenMenusQuery.queryKey,
        await showInMenu(PLUGIN, shown),
      )
    } catch {
      client.setQueryData(hiddenMenusQuery.queryKey, before)
      showToast(text.saveFailed, 'error')
    }
  }

  const remove = async (position: Position) => {
    if (busy) return
    setBusy(true)
    let next: typeof asking = null
    let gone = false
    try {
      await request(`/positions/${position.id}`, 'DELETE')
      showToast(words.deleted)
      gone = true
    } catch (cause) {
      const status = cause instanceof ContentRequestError ? cause.status : 0
      if (status === 409) {
        // Someone has put a banner there in the meantime, or deleted the others.
        const now = (await refetch()).data?.find(({ id }) => id === position.id)
        next = { position: now ?? position, what: 'kept' }
      } else if (status !== 404) showToast(text.deleteFailed, 'error')
    }
    const after = beside(positions?.map(({ id }) => id) ?? [], position.id)
    await reload()
    setBusy(false)
    setAsking(next)
    if (gone) {
      focusFirst([`#position-row-${after}`, `#position-card-${after}`])
    }
  }

  const menu = (position: Position, place: 'card' | 'row', index: number) => {
    const label = text.menuOf(position.name)
    const count = positions?.length ?? 0
    const stays = position.banners + position.inTrash > 0 || count === 1
    const own: SheetAction[] = [
      {
        icon: <PencilSimpleIcon size={20} />,
        label: words.rename,
        onSelect: () => setAsking({ position, what: 'rename' }),
      },
      {
        danger: true,
        icon: <TrashIcon size={20} />,
        label: text.delete,
        onSelect: () =>
          setAsking({ position, what: stays ? 'kept' : 'delete' }),
      },
    ]
    return (
      <ActionMenu
        actions={own}
        id={`position-${place}-${position.id}`}
        label={label}
        mobileActions={[
          {
            disabled: index === 0,
            icon: <ArrowUpIcon size={20} />,
            label: text.order.up,
            onSelect: () => void move(position, -1),
          },
          {
            disabled: index === count - 1,
            icon: <ArrowDownIcon size={20} />,
            label: text.order.down,
            onSelect: () => void move(position, 1),
          },
          { ...own[0], separated: true },
          own[1],
        ]}
      >
        {(trigger) => (
          <IconButton {...trigger} aria-label={label}>
            <DotsThreeVerticalIcon aria-hidden="true" size={20} />
          </IconButton>
        )}
      </ActionMenu>
    )
  }

  return (
    <PageBody
      action={
        <Button
          icon={<PlusIcon aria-hidden="true" size={20} />}
          onClick={() => setAsking({ what: 'add' })}
        >
          {words.add}
        </Button>
      }
      back={{ href: BANNERS_PATH, label: text.back }}
      title={text.settings}
    >
      <MenuCard
        inMenu={{
          ...inMenu,
          change: (shown) => void showPlugin(shown === true),
        }}
      />
      <VStack as="section" gap="16px">
        <Text as="h2" color="$title" m="0" typography="h3">
          {words.title}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {words.help}
        </Text>
        {positions && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            <Text color="$caption" typography="caption">
              {text.total(positions.length)}
            </Text>
          </Flex>
        )}
        {error && !positions ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={text.failed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => void refetch()}
                variant="secondary"
              >
                {text.retry}
              </Button>
            </ListMessage>
          </Box>
        ) : (
          <>
            <Box
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              display={['none', 'block']}
              overflow="hidden"
            >
              <Box
                aria-label={words.title}
                as="table"
                borderCollapse="collapse"
                selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
                tableLayout="fixed"
                w="100%"
              >
                <thead>
                  <Box as="tr" bg="$gray100" h="48px">
                    <Box {...head} as="th" scope="col" w="110px">
                      {text.order.label}
                    </Box>
                    <Box {...head} as="th" scope="col">
                      {text.position}
                    </Box>
                    <Box
                      {...head}
                      as="th"
                      scope="col"
                      textAlign="right"
                      w="120px"
                    >
                      {text.banner}
                    </Box>
                    <Box
                      {...head}
                      aria-label={text.actions}
                      as="th"
                      scope="col"
                      w="68px"
                    />
                  </Box>
                </thead>
                <tbody>
                  {!positions &&
                    LOADING_ROWS.map((row) => (
                      <Box key={row} as="tr" h="64px">
                        <Box {...cell} as="td" colSpan={4}>
                          <Skeleton height="12px" width="320px" />
                        </Box>
                      </Box>
                    ))}
                  {positions?.map((position, index) => (
                    <Box key={position.id} as="tr" h="64px">
                      <Box {...cell} as="td">
                        <OrderButtons
                          count={positions.length}
                          index={index}
                          name={position.name}
                          onMove={(by) => void move(position, by)}
                          text={text.order}
                        />
                      </Box>
                      <Box {...cell} as="th" scope="row">
                        <VStack gap="2px">
                          <Text
                            {...oneLine}
                            color="$title"
                            typography="body600"
                          >
                            {position.name}
                          </Text>
                          <Text
                            {...oneLine}
                            color="$caption"
                            typography="caption"
                          >
                            {position.slug}
                          </Text>
                        </VStack>
                      </Box>
                      <Box
                        {...cell}
                        as="td"
                        color="$text"
                        textAlign="right"
                        typography="body"
                      >
                        {words.banners(position.banners)}
                      </Box>
                      <Box {...cell} as="td">
                        {menu(position, 'row', index)}
                      </Box>
                    </Box>
                  ))}
                </tbody>
              </Box>
            </Box>
            <VStack
              as="ul"
              display={['flex', 'none']}
              gap="8px"
              listStyle="none"
              m="0"
              p="0"
            >
              {!positions &&
                LOADING_ROWS.map((row) => (
                  <Box key={row} as="li" h="106px">
                    <Skeleton height="100%" width="100%" />
                  </Box>
                ))}
              {positions?.map((position, index) => (
                <Flex
                  key={position.id}
                  as="li"
                  bg="$containerBackground"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  gap="12px"
                  p="16px"
                >
                  <VStack flex="1" gap="6px" minW="0">
                    <Text
                      color="$title"
                      overflowWrap="anywhere"
                      typography="body600"
                    >
                      {position.name}
                    </Text>
                    <Text
                      color="$caption"
                      overflowWrap="anywhere"
                      typography="caption"
                    >
                      {position.slug}
                    </Text>
                    <Text color="$caption" typography="caption">
                      {words.bannersOf(position.banners)}
                    </Text>
                  </VStack>
                  {menu(position, 'card', index)}
                </Flex>
              ))}
            </VStack>
            {positions && (
              <Text
                color="$caption"
                display={['none', 'block']}
                typography="body"
              >
                {text.total(positions.length)}
              </Text>
            )}
          </>
        )}
      </VStack>
      {asking?.what === 'add' && (
        <PositionDialog onClose={close} onSaved={reload} text={text} />
      )}
      {asking?.what === 'rename' && (
        <PositionDialog
          onClose={close}
          onSaved={reload}
          position={asking.position}
          text={text}
        />
      )}
      {asking?.what === 'kept' && (
        <KeptPosition
          onClose={close}
          only={positions?.length === 1}
          onShow={() =>
            router.push(`${BANNERS_PATH}?position=${asking.position.slug}`)
          }
          onShowTrash={() => router.push('/trash')}
          position={asking.position}
          text={text}
        />
      )}
      {asking?.what === 'delete' && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={close}
          onConfirm={() => void remove(asking.position)}
          title={words.deleteTitle}
        >
          <NameList more={String} names={[asking.position.name]} />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {words.deleteText(asking.position.slug)}
          </Text>
        </Question>
      )}
    </PageBody>
  )
}
