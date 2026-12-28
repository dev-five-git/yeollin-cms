'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { type ReactNode, useState } from 'react'
import { flushSync } from 'react-dom'

import { ActionSheet, type SheetAction } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Switch } from '@/components/common/Switch'
import { useLocale } from '@/lib/locale'
import { wholeCell } from '@/lib/press-row'

import type { DashboardText } from './dashboard-text'

export interface ArrangeRow {
  /** What it belongs to, next to its name. */
  badge?: string
  /** What the columns between the name and the switch show. */
  cells: ReactNode[]
  key: string
  /** In place of the buttons, for one that nobody edits or removes. */
  kept?: string
  /** Marks a row that was not there when the list was last saved. */
  new?: boolean
  name: string
  onEdit?: () => void
  onRemove?: () => void
  shown: boolean
  /** Stands in for the columns on mobile. */
  summary: string
  /** Badge next to the switch on mobile. */
  tag?: string
}

export interface ArrangeListProps {
  /** Widths are in pixels. */
  columns: { label: string; width: number }[]
  /** Header of the first column after the order. */
  nameLabel: string
  onMove: (from: number, to: number) => void
  onShow: (index: number, shown: boolean) => void
  rows: ArrangeRow[]
  text: DashboardText['setup']
  title: string
}

/** Rows that people put in order and turn on or off. */
export function ArrangeList(props: ArrangeListProps) {
  const { onMove, rows, text } = props
  const [announcement, setAnnouncement] = useState('')

  /** Moves a row and says where it went, since the change is only visible. */
  const move = (index: number, by: -1 | 1) => {
    const target = index + by
    flushSync(() => {
      onMove(index, target)
      setAnnouncement(text.moved(rows[index].name, target + 1))
    })
    return target
  }

  return (
    // What is only read out stays here. It would make the page longer elsewhere.
    <Box pos="relative">
      <Box display={['none', 'block']}>
        <ArrangeTable {...props} move={move} />
      </Box>
      <Box display={['block', 'none']}>
        <ArrangeCards {...props} move={move} />
      </Box>
      <Box
        aria-live="polite"
        boxSize="1px"
        clipPath="inset(50%)"
        overflow="hidden"
        pos="absolute"
      >
        {announcement}
      </Box>
    </Box>
  )
}

type Move = (index: number, by: -1 | 1) => number

const cell = { px: '16px', py: '8px' } as const

const WIDTHS = {
  actions: 142,
  /** With a badge next to the name. */
  badged: 230,
  name: 150,
  order: 110,
}
/** The English words are shorter, where those of the other columns are longer. */
const SHOWN = { en: 120, ko: 140 }

function ArrangeTable({
  columns,
  move,
  nameLabel,
  onShow,
  rows,
  text,
  title,
}: ArrangeListProps & { move: Move }) {
  const shownWidth = SHOWN[useLocale()]
  const editable = rows.some((row) => row.onEdit || row.kept)
  // Narrower than this, the table scrolls inside its frame.
  const minWidth =
    WIDTHS.order +
    (rows.some((row) => row.badge) ? WIDTHS.badged : WIDTHS.name) +
    shownWidth +
    (editable ? WIDTHS.actions : 0) +
    columns.reduce((sum, column) => sum + column.width, 0)

  const step = (index: number, by: -1 | 1) => {
    const target = move(index, by)
    const { key } = rows[index]
    // Moving the row took the focus off the button. At either end that button
    // has nothing left to do, so the other one gets it.
    const direction = by < 0 ? 'up' : 'down'
    const other = by < 0 ? 'down' : 'up'
    const atEnd = target === (by < 0 ? 0 : rows.length - 1)
    document.getElementById(`${atEnd ? other : direction}-${key}`)?.focus()
  }

  return (
    <Box
      border="solid 1px $borderLight"
      borderRadius="12px"
      overflowX="auto"
      pos="relative"
    >
      <Box
        aria-label={title}
        as="table"
        borderCollapse="collapse"
        style={{ minWidth }}
        tableLayout="fixed"
        w="100%"
      >
        <thead>
          <Box as="tr" bg="$gray100" borderBottom="solid 1px $border" h="48px">
            <HeaderCell width={WIDTHS.order}>{text.order}</HeaderCell>
            <HeaderCell>{nameLabel}</HeaderCell>
            {columns.map((column) => (
              <HeaderCell key={column.label} width={column.width}>
                {column.label}
              </HeaderCell>
            ))}
            <HeaderCell width={shownWidth}>{text.shownColumn}</HeaderCell>
            {editable && (
              <th
                aria-label={text.actions}
                scope="col"
                style={{ width: WIDTHS.actions }}
              />
            )}
          </Box>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <Box
              key={row.key}
              as="tr"
              borderTop={index ? 'solid 1px $borderLight' : 'none'}
              h="56px"
            >
              <Box as="td" {...cell}>
                <Flex gap="4px">
                  <IconButton
                    aria-label={`${row.name}: ${text.up}`}
                    disabled={!index}
                    id={`up-${row.key}`}
                    onClick={() => step(index, -1)}
                    outlined
                  >
                    <ArrowUpIcon aria-hidden="true" size={20} />
                  </IconButton>
                  <IconButton
                    aria-label={`${row.name}: ${text.down}`}
                    disabled={index === rows.length - 1}
                    id={`down-${row.key}`}
                    onClick={() => step(index, 1)}
                    outlined
                  >
                    <ArrowDownIcon aria-hidden="true" size={20} />
                  </IconButton>
                </Flex>
              </Box>
              <Box as="th" scope="row" textAlign="left" {...cell}>
                <Flex alignItems="center" gap="8px">
                  <Text
                    color="$title"
                    minW="0"
                    overflowWrap="anywhere"
                    typography="body600"
                    wordBreak="keep-all"
                  >
                    {row.name}
                  </Text>
                  {row.badge && <Badge>{row.badge}</Badge>}
                  {row.new && <Badge tone="primary">{text.new}</Badge>}
                </Flex>
              </Box>
              {row.cells.map((content, column) => (
                <Box key={column} as="td" {...cell}>
                  {content}
                </Box>
              ))}
              <Box as="td" {...cell} className={wholeCell}>
                <Switch
                  checked={row.shown}
                  label={text.show(row.name)}
                  onChange={(shown) => onShow(index, shown)}
                  words={{ off: text.hidden, on: text.shown }}
                />
              </Box>
              {editable && !row.onEdit && (
                <Box as="td" {...cell}>
                  <Text
                    color="$caption"
                    typography="caption"
                    wordBreak="keep-all"
                  >
                    {row.kept}
                  </Text>
                </Box>
              )}
              {editable && row.onEdit && (
                <Box as="td" {...cell}>
                  <Flex gap="8px">
                    <Button
                      aria-label={`${row.name}: ${text.change}`}
                      onClick={row.onEdit}
                      size="sm"
                      variant="secondary"
                    >
                      {text.change}
                    </Button>
                    <Button
                      aria-label={`${row.name}: ${text.remove}`}
                      onClick={row.onRemove}
                      size="sm"
                      variant="secondary"
                    >
                      {text.remove}
                    </Button>
                  </Flex>
                </Box>
              )}
            </Box>
          ))}
        </tbody>
      </Box>
    </Box>
  )
}

function HeaderCell({ children, width }: { children: string; width?: number }) {
  return (
    <Box
      as="th"
      color="$text"
      px="16px"
      scope="col"
      style={{ width }}
      textAlign="left"
      typography="body700"
      whiteSpace="nowrap"
    >
      {children}
    </Box>
  )
}

function ArrangeCards({
  move,
  onShow,
  rows,
  text,
}: ArrangeListProps & { move: Move }) {
  const [openKey, setOpenKey] = useState<string | null>(null)
  const index = rows.findIndex((row) => row.key === openKey)
  const row = rows.at(index)
  const actions: SheetAction[] = []
  if (index > 0) {
    actions.push({
      icon: <ArrowUpIcon size={16} />,
      label: text.up,
      onSelect: () => move(index, -1),
    })
  }
  if (index < rows.length - 1) {
    actions.push({
      icon: <ArrowDownIcon size={16} />,
      label: text.down,
      onSelect: () => move(index, 1),
    })
  }
  if (row?.onEdit) {
    actions.push({
      icon: <PencilSimpleIcon size={16} />,
      label: text.change,
      onSelect: row.onEdit,
      separated: actions.length > 0,
    })
  }
  if (row?.onRemove) {
    actions.push({
      icon: <XIcon size={16} />,
      label: text.remove,
      onSelect: row.onRemove,
    })
  }
  const [open, setOpen] = useState(false)

  return (
    <>
      <VStack as="ul" gap="8px" listStyle="none" m="0" p="0">
        {rows.map((item, position) => (
          <Flex
            key={item.key}
            alignItems="center"
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <VStack flex="1" gap="4px" minW="0">
              <Flex alignItems="center" flexWrap="wrap" gap="6px">
                {item.new && <Badge tone="primary">{text.new}</Badge>}
                {item.badge && <Badge>{item.badge}</Badge>}
                <Text
                  color="$title"
                  overflowWrap="anywhere"
                  typography="body600"
                  wordBreak="keep-all"
                >
                  {item.name}
                </Text>
              </Flex>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {item.summary}
              </Text>
              <Flex alignItems="center" gap="10px" pt="2px">
                {item.tag && <Badge>{item.tag}</Badge>}
                <Switch
                  checked={item.shown}
                  label={text.show(item.name)}
                  onChange={(shown) => onShow(position, shown)}
                  words={{ off: text.hidden, on: text.shown }}
                />
              </Flex>
            </VStack>
            {(rows.length > 1 || item.onEdit) && (
              <IconButton
                aria-haspopup="dialog"
                aria-label={`${item.name}: ${text.actions}`}
                onClick={() => {
                  setOpenKey(item.key)
                  setOpen(true)
                }}
              >
                <DotsThreeVerticalIcon aria-hidden="true" size={20} />
              </IconButton>
            )}
          </Flex>
        ))}
      </VStack>
      <ActionSheet
        actions={actions}
        label={row?.name ?? ''}
        onClose={() => setOpen(false)}
        open={open}
      />
    </>
  )
}
