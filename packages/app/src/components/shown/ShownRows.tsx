'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { EyeSlashIcon } from '@phosphor-icons/react/dist/ssr/EyeSlash'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import type { SheetAction } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import { contentText } from '@/components/content/list-words'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { columnWidth, LIST_WIDTH, marksWidth } from '@/lib/column-width'
import { useLocale } from '@/lib/locale'
import { pressRowLink, wholeCell } from '@/lib/press-row'
import { pressTitle } from '@/lib/press-title'

import { canShowAgain, SHOWING_TONES, type ShownItem } from './shown'
import type { ShownText } from './shown-text'

const LOADING_ROWS = [0, 1, 2]

/** A table, or cards on mobile. Figma: 10:30949, 124:178094, and 10:31842. */
export function ShownRows<Item extends ShownItem>({
  addressOf,
  first,
  id,
  nameOf,
  noteOf,
  onDelete,
  onMove,
  onShowAgain,
  onStop,
  preview,
  rows,
  sortable,
  text,
  today,
  total,
}: {
  addressOf: (item: Item) => string
  /** Place of the first row in the whole list. */
  first: number
  /** Begins the IDs of the menus. */
  id: string
  nameOf: (item: Item) => string
  /** In small letters below the name. */
  noteOf: (item: Item) => string
  onDelete: (item: Item) => void
  onMove: (item: Item, by: -1 | 1) => void
  onShowAgain: (item: Item) => void
  onStop: (item: Item) => void
  /** A column of its own, with what it is called. */
  preview?: { label: string; of: (item: Item) => ReactNode }
  /** Nothing while they load. */
  rows?: Item[]
  /** Nobody can tell where something goes while others are hidden. */
  sortable: boolean
  text: ShownText
  today: string
  total: number
}) {
  const locale = useLocale()
  const words = contentText(locale, text.noun)
  const height = preview ? '64px' : '56px'
  // With one language there is nothing to tell apart.
  const languages = Math.max(
    ...(rows ?? []).map((item) => item.languages.length),
    0,
  )
  const translated = languages > 1

  const menu = (item: Item, place: 'card' | 'row', index: number) => {
    const label = text.menuOf(nameOf(item))
    const own: SheetAction[] = [
      ...(item.showing === 'shown'
        ? [
            {
              icon: <EyeSlashIcon size={20} />,
              label: text.stop,
              onSelect: () => onStop(item),
            },
          ]
        : canShowAgain(item, today)
          ? [
              {
                icon: <EyeIcon size={20} />,
                label: text.showAgain,
                onSelect: () => onShowAgain(item),
              },
            ]
          : []),
      {
        danger: true,
        icon: <TrashIcon size={20} />,
        label: text.delete,
        onSelect: () => onDelete(item),
      },
    ]
    return (
      <ActionMenu
        actions={own}
        id={`${id}-${place}-${item.id}`}
        label={label}
        mobileActions={[
          {
            disabled: !sortable || first + index === 0,
            icon: <ArrowUpIcon size={20} />,
            label: text.order.up,
            onSelect: () => onMove(item, -1),
          },
          {
            disabled: !sortable || first + index === total - 1,
            icon: <ArrowDownIcon size={20} />,
            label: text.order.down,
            onSelect: () => onMove(item, 1),
          },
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
  const period = ({ endsOn, startsOn }: Item) =>
    `${startsOn} ~ ${endsOn ?? text.period.stays}`
  const state = ({ showing }: Item) => (
    <Badge tone={SHOWING_TONES[showing]}>{text.showing[showing]}</Badge>
  )
  const nameLink = (item: Item) => (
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
      href={addressOf(item)}
      title={nameOf(item)}
    >
      {nameOf(item)}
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
          aria-label={text.title}
          as="table"
          borderCollapse="collapse"
          minW="var(--min)"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          styleVars={{ min: `${LIST_WIDTH}px` }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="110px">
                {text.order.label}
              </Box>
              {preview && (
                <Box {...head} as="th" scope="col" w="136px">
                  {preview.label}
                </Box>
              )}
              <Box {...head} as="th" scope="col">
                {text.noun}
              </Box>
              {translated && (
                <Box
                  {...head}
                  as="th"
                  scope="col"
                  styleVars={{ width: marksWidth(languages) }}
                  w="var(--width)"
                >
                  {text.languages}
                </Box>
              )}
              <Box
                {...head}
                as="th"
                scope="col"
                styleVars={{ width: columnWidth(212, 240) }}
                w="var(--width)"
              >
                {text.period.label}
              </Box>
              <Box {...head} as="th" scope="col" w="120px">
                {text.status}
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
                <Box key={row} as="tr" h={height}>
                  <Box {...cell} as="td" colSpan={7}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((item, index) => (
              <Box
                key={item.id}
                _hover={{ bg: '$rowHover' }}
                as="tr"
                cursor="pointer"
                h={height}
                onClick={pressRowLink}
                styleVars={{
                  iconHover: 'light-dark(var(--gray200), var(--gray300))',
                }}
                transition="background-color 160ms"
              >
                <Box {...cell} as="td" data-own>
                  <OrderButtons
                    count={total}
                    index={first + index}
                    locked={!sortable}
                    name={nameOf(item)}
                    onMove={(by) => onMove(item, by)}
                    text={text.order}
                  />
                </Box>
                {preview && (
                  <Box {...cell} as="td">
                    {preview.of(item)}
                  </Box>
                )}
                <Box {...cell} as="th" scope="row">
                  <VStack gap="2px">
                    {nameLink(item)}
                    {noteOf(item) && (
                      <Text {...oneLine} color="$caption" typography="caption">
                        {noteOf(item)}
                      </Text>
                    )}
                  </VStack>
                </Box>
                {translated && (
                  <Box {...cell} as="td">
                    <LanguageMarks languages={item.languages} text={words} />
                  </Box>
                )}
                <Box
                  {...cell}
                  {...oneLine}
                  as="td"
                  color="$text"
                  typography="body"
                >
                  {period(item)}
                </Box>
                <Box {...cell} as="td">
                  <Flex>{state(item)}</Flex>
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  {menu(item, 'row', index)}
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
            <Box key={row} as="li" h="152px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((item, index) => (
          <Flex
            key={item.id}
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
              {nameLink(item)}
              {noteOf(item) && (
                <Text
                  color="$caption"
                  overflowWrap="anywhere"
                  typography="caption"
                >
                  {noteOf(item)}
                </Text>
              )}
              <Text color="$caption" typography="caption">
                {period(item)}
              </Text>
              <Flex
                alignItems="center"
                columnGap="10px"
                flexWrap="wrap"
                rowGap="6px"
              >
                {preview?.of(item)}
                {state(item)}
                {translated && (
                  <LanguageMarks languages={item.languages} text={words} />
                )}
              </Flex>
            </VStack>
            {menu(item, 'card', index)}
          </Flex>
        ))}
      </VStack>
    </>
  )
}
