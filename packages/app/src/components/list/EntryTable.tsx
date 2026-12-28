'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import Link from 'next/link'
import { useRouter } from 'next/navigation'
import type { ReactNode } from 'react'

import { TintedGround } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { Skeleton } from '@/components/common/Skeleton'
import type { ListQuery } from '@/lib/content'
import { useLocale } from '@/lib/locale'
import { pressRow, wholeCell } from '@/lib/press-row'
import { pressTitle } from '@/lib/press-title'

import { listText } from './list-text'
import { ListMessage } from './ListMessage'
import type { Selection } from './use-selection'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

export interface EntryColumn<T> {
  cell: (entry: T) => ReactNode
  key: string
  /** People can sort by it. */
  sort?: ListQuery['sort']
  /** The latest come first, and nobody can change that. */
  sorted?: boolean
  title: string
  /** One column goes without, and takes what the others leave. */
  width?: string
}

/** A line of a card while it loads, as high as its text will be. */
export function SkeletonLine({
  typography,
  width,
}: {
  typography: 'body600' | 'caption'
  width: string
}) {
  return (
    <Text alignItems="center" display="flex" typography={typography}>
      {'\u200b'}
      <Skeleton height="12px" width={width} />
    </Text>
  )
}

/** One line of text in a cell. */
export function CellText({
  children,
  muted = false,
}: {
  children: ReactNode
  muted?: boolean
}) {
  return (
    <Text
      color={muted ? '$caption' : '$text'}
      display="block"
      overflow="hidden"
      textOverflow="ellipsis"
      typography="body"
      whiteSpace="nowrap"
    >
      {children}
    </Text>
  )
}

/** Leads to an entry. */
export function EntryLink({
  children,
  href,
}: {
  children: ReactNode
  href: string
}) {
  return (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: 'block',
        minW: '0',
        overflow: 'hidden',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: 'nowrap',
      })}
      href={href}
    >
      {children}
    </Link>
  )
}

function SortButton({
  children,
  onSort,
  query,
  sort,
}: {
  children: ReactNode
  onSort: (values: Pick<ListQuery, 'order' | 'sort'>) => void
  query: ListQuery
  sort: ListQuery['sort']
}) {
  const active = query.sort === sort
  const Arrow = query.order === 'asc' ? ArrowUpIcon : ArrowDownIcon
  const turned = query.order === 'asc' ? 'desc' : 'asc'
  return (
    <Box
      _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
      alignItems="center"
      as="button"
      bg="transparent"
      border="none"
      borderRadius="4px"
      color="$text"
      cursor="pointer"
      display="flex"
      gap="4px"
      onClick={() =>
        onSort({
          order: active ? turned : sort === 'title' ? 'asc' : 'desc',
          sort,
        })
      }
      p="0"
      type="button"
      typography="body700"
    >
      {children}
      {active && (
        <Flex color="$link">
          <Arrow aria-hidden="true" size={16} />
        </Flex>
      )}
    </Box>
  )
}

/**
 * Entries that people open, sort, and select: a table, or cards on small screens.
 * Figma: CT-05 (10:8624) and CT-03 (10:28342).
 */
export function EntryTable<T extends { id: string }>({
  addressOf,
  card,
  cardSkeleton,
  columns,
  empty,
  entries,
  failed,
  filtered,
  label,
  minW,
  nameOf,
  none,
  onClear,
  onRetry,
  onSort = () => {},
  query,
  rowAction,
  rowHeight,
  selection,
  stale,
  total,
  totalText,
}: {
  addressOf: (id: string) => string
  /** The same entry on small screens. */
  card: (entry: T) => ReactNode
  cardSkeleton: ReactNode
  columns: EntryColumn<T>[]
  /** Instead of the entries, while nobody has written any. */
  empty: ReactNode
  /** Nothing while they load for the first time. */
  entries?: T[]
  /** They could not be loaded. */
  failed: boolean
  /** There may be others that the filters leave out. */
  filtered: boolean
  label: string
  /** Below this the table scrolls sideways. */
  minW: string
  nameOf: (entry: T) => string
  /** Nothing fits the filters, where the usual words do not say it well. */
  none?: string
  /** Look at everything again. */
  onClear: () => void
  onRetry: () => void
  onSort?: (values: Pick<ListQuery, 'order' | 'sort'>) => void
  /** Only for columns that people can sort by. */
  query?: ListQuery
  /** A button at the end of a row, with a name for the column. */
  rowAction?: { of: (entry: T) => ReactNode; title: string }
  rowHeight: string
  /** Left out where there is nothing to do with several of them. */
  selection?: Selection<T>
  /** The entries are still those of the page before. */
  stale: boolean
  total: number
  /** The total in words, where the usual ones do not fit. */
  totalText?: string
}) {
  const locale = useLocale()
  const words = listText(locale)
  const router = useRouter()
  const rows = entries ?? []
  const chosen = selection?.chosen ?? []
  const has = (id: string) => Boolean(selection?.has(id))

  const all = rows.length > 0 && chosen.length === rows.length
  const selectAll = (visible: boolean) => (
    <LabeledCheckbox
      aria-label={visible ? undefined : words.selectAll}
      checked={all}
      indeterminate={chosen.length > 0 && !all}
      onChange={(on) =>
        selection?.toggle(
          rows.map(({ id }) => id),
          on,
        )
      }
    >
      {visible ? words.selectAll : undefined}
    </LabeledCheckbox>
  )
  const select = (entry: T) => (
    <Checkbox
      aria-label={words.select(nameOf(entry))}
      checked={has(entry.id)}
      onChange={(on) => selection?.toggle([entry.id], on)}
    />
  )
  const sortState = (sort: ListQuery['sort']) =>
    query?.sort !== sort
      ? 'none'
      : query?.order === 'asc'
        ? 'ascending'
        : 'descending'

  const message =
    failed && !entries ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={onRetry}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : !entries || total > 0 || stale ? null : filtered ? (
      <ListMessage
        icon={<MagnifyingGlassIcon size={24} />}
        title={none ?? words.none}
      >
        <Button onClick={onClear} variant="secondary">
          {words.clear}
        </Button>
      </ListMessage>
    ) : (
      empty
    )

  return (
    <>
      {rows.length > 0 && (
        <Flex
          alignItems="center"
          display={['flex', 'none']}
          justifyContent={selection ? 'space-between' : 'flex-end'}
        >
          {selection && selectAll(true)}
          <Text color="$caption" typography="caption">
            {totalText ?? words.total(total)}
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
        <Box
          aria-busy={!entries || stale}
          aria-label={entries ? undefined : words.loading}
          opacity={stale ? 0.6 : 1}
        >
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            display={['none', 'block']}
            overflowX="auto"
          >
            <Box
              aria-label={label}
              as="table"
              borderCollapse="collapse"
              minW="var(--min)"
              styleVars={{ min: minW }}
              tableLayout="fixed"
              w="100%"
            >
              <thead>
                <Box as="tr" bg="$gray100" h="48px">
                  {selection && (
                    <Box
                      {...cell}
                      as="th"
                      borderColor="$border"
                      pr="0"
                      scope="col"
                      w="48px"
                    >
                      {selectAll(false)}
                    </Box>
                  )}
                  {columns.map(
                    ({ key, sort, sorted, title, width = 'auto' }) => (
                      <Box
                        key={key}
                        {...cell}
                        aria-sort={
                          sort
                            ? sortState(sort)
                            : sorted
                              ? 'descending'
                              : undefined
                        }
                        as="th"
                        borderColor="$border"
                        color="$text"
                        scope="col"
                        styleVars={{ width }}
                        typography="body700"
                        w="var(--width)"
                      >
                        {sort && query ? (
                          <SortButton onSort={onSort} query={query} sort={sort}>
                            {title}
                          </SortButton>
                        ) : sorted ? (
                          <Flex alignItems="center" gap="4px">
                            {title}
                            <Flex color="$link">
                              <ArrowDownIcon aria-hidden="true" size={16} />
                            </Flex>
                          </Flex>
                        ) : (
                          title
                        )}
                      </Box>
                    ),
                  )}
                  {rowAction && (
                    <Box
                      {...cell}
                      aria-label={rowAction.title}
                      as="th"
                      borderColor="$border"
                      scope="col"
                      w="64px"
                    />
                  )}
                </Box>
              </thead>
              <tbody>
                {!entries &&
                  [0, 1, 2, 3, 4].map((row) => (
                    <Box
                      key={row}
                      as="tr"
                      h="var(--row)"
                      styleVars={{ row: rowHeight }}
                    >
                      <Box
                        {...cell}
                        as="td"
                        colSpan={
                          columns.length +
                          (rowAction ? 1 : 0) +
                          (selection ? 1 : 0)
                        }
                      >
                        <Skeleton height="12px" width="320px" />
                      </Box>
                    </Box>
                  ))}
                {rows.map((entry) => (
                  <Box
                    key={entry.id}
                    _hover={{ bg: has(entry.id) ? '$primaryBg' : '$rowHover' }}
                    as="tr"
                    bg={has(entry.id) ? '$primaryBg' : 'transparent'}
                    cursor="pointer"
                    h="var(--row)"
                    onClick={pressRow(() => router.push(addressOf(entry.id)))}
                    styleVars={{
                      iconHover: 'light-dark(var(--gray200), var(--gray300))',
                      row: rowHeight,
                    }}
                    transition="background-color 160ms"
                  >
                    {selection && (
                      <Box {...cell} as="td" className={wholeCell} pr="0">
                        {select(entry)}
                      </Box>
                    )}
                    {columns.map((column) => (
                      <Box key={column.key} {...cell} as="td">
                        <TintedGround tinted={has(entry.id)}>
                          {column.cell(entry)}
                        </TintedGround>
                      </Box>
                    ))}
                    {rowAction && (
                      <Box {...cell} as="td" className={wholeCell} px="12px">
                        {rowAction.of(entry)}
                      </Box>
                    )}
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
            {!entries &&
              [0, 1, 2].map((row) => (
                <VStack
                  key={row}
                  as="li"
                  bg="$containerBackground"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  gap="6px"
                  p="16px"
                >
                  {/* Lines as high as those of a card, so nothing moves. */}
                  {cardSkeleton}
                </VStack>
              ))}
            {rows.map((entry) => (
              <Flex
                key={entry.id}
                as="li"
                bg={has(entry.id) ? '$primaryBg' : '$containerBackground'}
                border="solid 1px"
                borderColor={has(entry.id) ? '$primary' : '$borderLight'}
                borderRadius="12px"
                cursor="pointer"
                gap="12px"
                onClick={pressTitle}
                p="16px"
              >
                {selection && (
                  <Box flexShrink={0} pt="2px">
                    {select(entry)}
                  </Box>
                )}
                <VStack flex="1" gap="6px" minW="0">
                  <TintedGround tinted={has(entry.id)}>
                    {card(entry)}
                  </TintedGround>
                </VStack>
                {rowAction && (
                  <Box flexShrink={0} m="-8px">
                    {rowAction.of(entry)}
                  </Box>
                )}
              </Flex>
            ))}
          </VStack>
        </Box>
      )}
    </>
  )
}
