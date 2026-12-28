'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import type { ReactNode } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import type { SheetAction } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import type { EntryText } from '@/components/entry/entry-text'
import { ListMessage } from '@/components/list/ListMessage'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { wholeCell } from '@/lib/press-row'

const LOADING_ROWS = [0, 1, 2]

/** Something that administrators put in order, such as a category. */
export interface ArrangedRow {
  /** How many things are in it: in a column of its own, and where there is none. */
  count: { alone: string; column: string }
  id: string
  name: string
  /** In small letters below the name. */
  note: string
}

/** A table that people arrange, or cards on mobile. Figma: 263:84779 and 263:106734. */
export function ArrangedList<Row extends ArrangedRow>({
  actionsOf,
  columns,
  empty,
  failed,
  help,
  id,
  onMove,
  onRetry,
  rows,
  text,
  title,
}: {
  /** What the menu of a row has besides moving it. */
  actionsOf: (row: Row) => [SheetAction, ...SheetAction[]]
  columns: { count: string; name: string }
  /** Instead of the rows if there are none. */
  empty?: ReactNode
  failed: boolean
  help: string
  /** Begins the IDs of the menus. */
  id: string
  onMove: (row: Row, by: -1 | 1) => void
  onRetry: () => void
  /** Nothing while they load. */
  rows?: Row[]
  text: Pick<
    EntryText,
    'actions' | 'failed' | 'menuOf' | 'order' | 'retry' | 'total'
  >
  title: string
}) {
  const total = rows?.length ?? 0

  const menu = (row: Row, place: 'card' | 'row', index: number) => {
    const label = text.menuOf(row.name)
    const [first, ...rest] = actionsOf(row)
    return (
      <ActionMenu
        actions={[first, ...rest]}
        id={`${id}-${place}-${row.id}`}
        label={label}
        mobileActions={[
          {
            disabled: index === 0,
            icon: <ArrowUpIcon size={20} />,
            label: text.order.up,
            onSelect: () => onMove(row, -1),
          },
          {
            disabled: index === total - 1,
            icon: <ArrowDownIcon size={20} />,
            label: text.order.down,
            onSelect: () => onMove(row, 1),
          },
          { ...first, separated: true },
          ...rest,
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

  const message = failed ? (
    <ListMessage failed icon={<WifiSlashIcon size={24} />} title={text.failed}>
      <Button
        icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
        onClick={onRetry}
        variant="secondary"
      >
        {text.retry}
      </Button>
    </ListMessage>
  ) : rows?.length === 0 ? (
    empty
  ) : null

  return (
    <VStack as="section" gap="16px">
      <Text as="h2" color="$title" m="0" typography="h3">
        {title}
      </Text>
      <Text color="$caption" typography="caption" wordBreak="keep-all">
        {help}
      </Text>
      {total > 0 && (
        <Flex display={['flex', 'none']} justifyContent="flex-end">
          <Text color="$caption" typography="caption">
            {text.total(total)}
          </Text>
        </Flex>
      )}
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={[message ? 'block' : 'none', 'block']}
        overflow="hidden"
      >
        {!failed && (
          <Box
            aria-label={title}
            as="table"
            borderCollapse="collapse"
            display={['none', 'table']}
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
                  {columns.name}
                </Box>
                <Box {...head} as="th" scope="col" textAlign="right" w="120px">
                  {columns.count}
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
              {!rows &&
                LOADING_ROWS.map((row) => (
                  <Box key={row} as="tr" h="64px">
                    <Box {...cell} as="td" colSpan={4}>
                      <Skeleton height="12px" width="320px" />
                    </Box>
                  </Box>
                ))}
              {rows?.map((row, index) => (
                <Box key={row.id} as="tr" h="64px">
                  <Box {...cell} as="td">
                    <OrderButtons
                      count={total}
                      index={index}
                      name={row.name}
                      onMove={(by) => onMove(row, by)}
                      text={text.order}
                    />
                  </Box>
                  <Box {...cell} as="th" scope="row">
                    <VStack gap="2px">
                      <Text {...oneLine} color="$title" typography="body600">
                        {row.name}
                      </Text>
                      {row.note && (
                        <Text
                          {...oneLine}
                          color="$caption"
                          typography="caption"
                        >
                          {row.note}
                        </Text>
                      )}
                    </VStack>
                  </Box>
                  <Box
                    {...cell}
                    as="td"
                    color="$text"
                    textAlign="right"
                    typography="body"
                  >
                    {row.count.column}
                  </Box>
                  <Box {...cell} as="td" className={wholeCell}>
                    {menu(row, 'row', index)}
                  </Box>
                </Box>
              ))}
            </tbody>
          </Box>
        )}
        {message}
      </Box>
      {!message && (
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
              <Box key={row} as="li" h="106px">
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {rows?.map((row, index) => (
            <Flex
              key={row.id}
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
                  {row.name}
                </Text>
                {row.note && (
                  <Text
                    color="$caption"
                    overflowWrap="anywhere"
                    typography="caption"
                  >
                    {row.note}
                  </Text>
                )}
                <Text color="$caption" typography="caption">
                  {row.count.alone}
                </Text>
              </VStack>
              {menu(row, 'card', index)}
            </Flex>
          ))}
        </VStack>
      )}
      {total > 0 && (
        <Text color="$caption" display={['none', 'block']} typography="body">
          {text.total(total)}
        </Text>
      )}
    </VStack>
  )
}
