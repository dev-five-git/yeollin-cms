'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import Link from 'next/link'

import { ActionMenu } from '@/components/common/ActionMenu'
import type { SheetAction } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { pressRowLink, wholeCell } from '@/lib/press-row'
import { pressTitle } from '@/lib/press-title'

import type { Board } from './api'
import type { BoardsText } from './boards-text'
import { postsAddress } from './posts-api'

const LOADING_ROWS = [0, 1, 2]

/** A table, or cards on mobile. Figma: 10:27097 and 124:174371. */
export function BoardRows({
  addressOf,
  called,
  onDelete,
  onMove,
  onOpen,
  onOpenPosts,
  onShow,
  rows,
  text,
}: {
  addressOf: (board: Board) => string
  called: (board: Board) => string
  onDelete: (board: Board) => void
  onMove: (board: Board, by: -1 | 1) => void
  onOpen: (board: Board) => void
  onOpenPosts: (board: Board) => void
  onShow: (board: Board, inMenu: boolean) => void
  /** Nothing while they load. */
  rows?: Board[]
  text: BoardsText
}) {
  const columns = [
    text.inMenu,
    text.categories.posts,
    text.categories.label,
    text.writing.approval,
    text.visibility.label,
  ]
  const categoriesOf = ({ categories, categoriesEnabled }: Board) =>
    categoriesEnabled && categories.length > 0
      ? text.categories.count(categories.length)
      : ''

  const menu = (board: Board, place: 'card' | 'row', index: number) => {
    const label = text.menuOf(called(board))
    const own: SheetAction[] = [
      {
        icon: <GearSixIcon size={20} />,
        label: text.settings,
        onSelect: () => onOpen(board),
      },
      {
        icon: <FileTextIcon size={20} />,
        label: text.postList,
        onSelect: () => onOpenPosts(board),
      },
      {
        danger: true,
        icon: <TrashIcon size={20} />,
        label: text.delete,
        onSelect: () => onDelete(board),
      },
    ]
    const moves: SheetAction[] = [
      {
        disabled: index === 0,
        icon: <ArrowUpIcon size={20} />,
        label: text.categories.up,
        onSelect: () => onMove(board, -1),
      },
      {
        disabled: index === (rows?.length ?? 0) - 1,
        icon: <ArrowDownIcon size={20} />,
        label: text.categories.down,
        onSelect: () => onMove(board, 1),
      },
    ]
    return (
      <ActionMenu
        actions={own}
        id={`board-${place}-${board.id}`}
        label={label}
        mobileActions={[
          ...moves,
          { ...own[0], separated: true },
          ...own.slice(1),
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
  const inMenu = (board: Board, words?: { off: string; on: string }) => (
    <Switch
      checked={board.inMenu}
      label={text.inMenuOf(called(board))}
      onChange={(shown) => onShow(board, shown)}
      words={words}
    />
  )
  const visibility = (board: Board) => (
    <Badge tone={board.public ? 'success' : 'neutral'}>
      {board.public ? text.public : text.private}
    </Badge>
  )
  const countLink = (board: Board, count: string) => (
    <Link
      aria-label={text.postsOf(called(board), board.posts ?? 0)}
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: 'inherit',
        textDecoration: 'none',
      })}
      href={postsAddress(board.slug)}
    >
      {count}
    </Link>
  )
  const nameLink = (board: Board) => (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: 'block',
        overflow: 'hidden',
        overflowWrap: 'anywhere',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: ['normal', 'nowrap'],
      })}
      href={addressOf(board)}
      title={called(board)}
    >
      {called(board)}
    </Link>
  )

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflowX="auto"
        pos="relative"
      >
        <Box
          aria-label={text.list}
          as="table"
          borderCollapse="collapse"
          minW="920px"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="110px">
                {text.categories.order}
              </Box>
              <Box {...head} as="th" scope="col">
                {text.board}
              </Box>
              {columns.map((column, index) => (
                <Box
                  key={column + String(index)}
                  {...head}
                  as="th"
                  scope="col"
                  textAlign={index === 1 ? 'right' : 'left'}
                  w={index === 2 || index === 3 ? '130px' : '120px'}
                >
                  {column}
                </Box>
              ))}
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
            {!rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="64px">
                  <Box {...cell} as="td" colSpan={8}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((board, index) => (
              <Box
                key={board.id}
                _hover={{ bg: '$rowHover' }}
                as="tr"
                cursor="pointer"
                h="64px"
                onClick={pressRowLink}
                styleVars={{
                  iconHover: 'light-dark(var(--gray200), var(--gray300))',
                }}
                transition="background-color 160ms"
              >
                <Box {...cell} as="td" data-own>
                  <OrderButtons
                    count={rows.length}
                    index={index}
                    name={called(board)}
                    onMove={(by) => onMove(board, by)}
                    text={text.categories}
                  />
                </Box>
                <Box {...cell} as="th" scope="row">
                  <VStack gap="2px">
                    {nameLink(board)}
                    <Text {...oneLine} color="$caption" typography="caption">
                      /{board.slug}
                    </Text>
                  </VStack>
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  {inMenu(board)}
                </Box>
                <Box
                  {...cell}
                  as="td"
                  className={wholeCell}
                  color="$text"
                  textAlign="right"
                  typography="body"
                >
                  {countLink(board, (board.posts ?? 0).toLocaleString())}
                </Box>
                <Box
                  {...cell}
                  as="td"
                  color={categoriesOf(board) ? '$text' : '$caption'}
                  typography="body"
                >
                  {categoriesOf(board) || '-'}
                </Box>
                <Box {...cell} as="td" color="$caption" typography="body">
                  <Flex>
                    {board.approvalEnabled ? (
                      <Badge tone="primary">{text.on}</Badge>
                    ) : (
                      '-'
                    )}
                  </Flex>
                </Box>
                <Box {...cell} as="td">
                  <Flex>{visibility(board)}</Flex>
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  {menu(board, 'row', index)}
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
        {!rows &&
          LOADING_ROWS.map((row) => (
            <Box key={row} as="li" h="134px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((board, index) => (
          <Flex
            key={board.id}
            as="li"
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            cursor="pointer"
            gap="12px"
            onClick={pressTitle}
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              {nameLink(board)}
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                /{board.slug}
              </Text>
              <Text color="$caption" typography="caption">
                {/* No link: the switch below it saves at once, and fingers would hit that. */}
                {text.categories.postsIn(board.posts ?? 0)}
                {categoriesOf(board) &&
                  ` · ${text.categories.countOf(board.categories.length)}`}
              </Text>
              <Flex
                alignItems="center"
                columnGap="10px"
                flexWrap="wrap"
                rowGap="6px"
              >
                {inMenu(board, { off: text.notInMenu, on: text.inMenu })}
                {board.approvalEnabled && (
                  <Badge tone="primary">{text.writing.approval}</Badge>
                )}
                {visibility(board)}
              </Flex>
            </VStack>
            {menu(board, 'card', index)}
          </Flex>
        ))}
      </VStack>
    </>
  )
}
