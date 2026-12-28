'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import type { ReactNode } from 'react'

import { Badge, TintedGround } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { wholeCell } from '@/lib/press-row'

import type { TrashItem } from './api'
import type { TrashText } from './trash-text'

/** Days that are left when the badge starts to warn. */
const SOON = 7

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

/** The width of the design at 1440px, and less on smaller screens. */
const upTo = (width: number, least: number) =>
  `clamp(${least}px, ${(width / 14.4).toFixed(4)}vw, ${width}px)`

/** An item as people read it. */
export interface TrashRow extends TrashItem {
  /** Days until it is gone for good. */
  days: number
  deletedTime: string
  expiresDay: string
  kindTitle: string
  person: string
  title: string
}

/** What was deleted: a table, or cards on mobile. Figma: SY-05 (10:19826). */
export function TrashRows({
  busy,
  oldestFirst,
  onPurge,
  onRestore,
  onSelect,
  onSort,
  rows,
  selectAll,
  selected,
  text,
}: {
  busy: boolean
  oldestFirst: boolean
  onPurge: (row: TrashRow) => void
  onRestore: (row: TrashRow) => void
  onSelect: (id: string, on: boolean) => void
  onSort: () => void
  /** Left out until they are known. */
  rows?: TrashRow[]
  selectAll: ReactNode
  selected: string[]
  text: TrashText
}) {
  const Arrow = oldestFirst ? ArrowUpIcon : ArrowDownIcon
  const checkbox = (row: TrashRow) => (
    <Checkbox
      aria-label={text.selectRow(row.title)}
      checked={selected.includes(row.id)}
      onChange={(on) => onSelect(row.id, on)}
    />
  )
  const buttons = (row: TrashRow, fullWidth: boolean) => (
    <>
      <Button
        aria-label={text.restoreRow(row.title)}
        data-restore=""
        disabled={busy}
        fullWidth={fullWidth}
        onClick={() => onRestore(row)}
        size="sm"
        variant="secondary"
      >
        {text.restore}
      </Button>
      <Button
        aria-label={text.purgeRow(row.title)}
        data-purge=""
        disabled={busy}
        fullWidth={fullWidth}
        onClick={() => onPurge(row)}
        size="sm"
        variant="dangerSecondary"
      >
        {text.purge}
      </Button>
    </>
  )
  const expiry = (row: TrashRow) => (
    <Flex alignItems="center" columnGap="8px" flexWrap="wrap" rowGap="2px">
      <Text color="$text" typography="body" whiteSpace="nowrap">
        {row.expiresDay}
      </Text>
      <TintedGround tinted={selected.includes(row.id)}>
        <Badge tone={row.days <= SOON ? 'warning' : 'neutral'}>
          {text.daysLeft(row.days)}
        </Badge>
      </TintedGround>
    </Flex>
  )
  const { columns } = text
  const heads = [
    { key: 'name', title: columns.name, width: 'auto' },
    { key: 'kind', title: columns.kind, width: upTo(100, 80) },
    { key: 'deletedBy', title: columns.deletedBy, width: upTo(120, 96) },
    { key: 'deletedAt', title: columns.deletedAt, width: upTo(180, 156) },
    { key: 'expires', title: columns.expires, width: upTo(200, 192) },
  ]

  return (
    <>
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
          minW="904px"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box
                {...cell}
                as="th"
                borderColor="$border"
                pr="0"
                scope="col"
                w="48px"
              >
                {selectAll}
              </Box>
              {heads.map(({ key, title, width }) => (
                <Box
                  key={key}
                  {...cell}
                  aria-sort={
                    key === 'deletedAt'
                      ? oldestFirst
                        ? 'ascending'
                        : 'descending'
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
                  {key === 'deletedAt' ? (
                    <Box
                      _focusVisible={{
                        boxShadow: '0 0 0 2px $primary',
                        outline: 'none',
                      }}
                      alignItems="center"
                      as="button"
                      bg="transparent"
                      border="none"
                      borderRadius="4px"
                      color="$text"
                      cursor="pointer"
                      display="flex"
                      gap="4px"
                      onClick={onSort}
                      p="0"
                      type="button"
                      typography="body700"
                    >
                      {title}
                      <Flex color="$link">
                        <Arrow aria-hidden="true" size={16} />
                      </Flex>
                    </Box>
                  ) : (
                    title
                  )}
                </Box>
              ))}
              <Box
                {...cell}
                aria-label={columns.actions}
                as="th"
                borderColor="$border"
                scope="col"
                w="200px"
              />
            </Box>
          </thead>
          <tbody>
            {!rows &&
              [0, 1, 2, 3, 4].map((row) => (
                <Box key={row} as="tr" h="56px">
                  <Box {...cell} as="td" colSpan={heads.length + 2}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((row) => (
              <Box
                key={row.id}
                as="tr"
                bg={selected.includes(row.id) ? '$primaryBg' : 'transparent'}
                h="56px"
              >
                <Box {...cell} as="td" className={wholeCell} pr="0">
                  {checkbox(row)}
                </Box>
                <Box
                  {...cell}
                  as="td"
                  color="$title"
                  overflowWrap="anywhere"
                  typography="body600"
                >
                  {row.title}
                </Box>
                <Box {...cell} as="td" color="$text" typography="body">
                  {row.kindTitle}
                </Box>
                <Box
                  {...cell}
                  as="td"
                  color="$text"
                  overflowWrap="anywhere"
                  typography="body"
                >
                  {row.person}
                </Box>
                <Box {...cell} as="td" color="$text" typography="body">
                  {row.deletedTime}
                </Box>
                <Box {...cell} as="td">
                  {expiry(row)}
                </Box>
                <Box {...cell} as="td">
                  <Flex gap="8px" justifyContent="flex-end">
                    {buttons(row, false)}
                  </Flex>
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
          [0, 1, 2].map((row) => (
            <Box
              key={row}
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              h="165px"
              p="16px"
            >
              <Skeleton height="12px" width="160px" />
            </Box>
          ))}
        {rows?.map((row) => (
          <Flex
            key={row.id}
            as="li"
            bg={
              selected.includes(row.id) ? '$primaryBg' : '$containerBackground'
            }
            border="solid 1px"
            borderColor={
              selected.includes(row.id) ? '$primary' : '$borderLight'
            }
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <Box flexShrink={0} pt="2px">
              {checkbox(row)}
            </Box>
            <VStack flex="1" gap="6px" minW="0">
              <Text color="$title" overflowWrap="anywhere" typography="body600">
                {row.title}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {[
                  `${columns.kind} ${row.kindTitle}`,
                  `${columns.deletedBy} ${row.person}`,
                  row.deletedTime,
                ].join(' · ')}
              </Text>
              <Flex alignItems="center" columnGap="6px" flexWrap="wrap">
                <Text color="$caption" typography="caption">
                  {columns.expires}
                </Text>
                {expiry(row)}
              </Flex>
              <Flex gap="8px" pt="4px">
                {buttons(row, true)}
              </Flex>
            </VStack>
          </Flex>
        ))}
      </VStack>
    </>
  )
}
