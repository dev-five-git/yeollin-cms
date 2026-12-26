import { Box, css, Text, VStack } from '@devup-ui/react'
import Link from 'next/link'
import type { MouseEvent, ReactNode } from 'react'

import { WholeDays } from '@/components/common/WholeDays'

export interface HistoryRow {
  badge: ReactNode
  /** Page about it. The title leads there, and so does the rest of the row. */
  href?: string
  /** Below the title on mobile. */
  note: string
  /** In the order of the columns, with the badge in its place. */
  cells: ReactNode[]
  title: string
}

/** A press beside the link counts as well, and asks first if there are edits. */
const follow = (event: MouseEvent<HTMLElement>) => {
  if ((event.target as Element).closest('a,button')) return
  event.currentTarget.querySelector('a')?.click()
}

const linked = (href: string | undefined, children: ReactNode) =>
  href ? (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: 'inherit',
        textDecoration: 'none',
      })}
      href={href}
    >
      {children}
    </Link>
  ) : (
    children
  )

/** Something that has happened several times: a table, or cards on mobile. */
export function HistoryTable({
  columns,
  label,
  minW,
  roomy = false,
  rows,
}: {
  columns: { title: string; width?: string }[]
  label: string
  /** Below this the table scrolls sideways. */
  minW: string
  /** For cells with more than one line. */
  roomy?: boolean
  rows: HistoryRow[]
}) {
  return (
    <>
      <Box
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
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          styleVars={{ min: minW }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              {columns.map(({ title, width = 'auto' }) => (
                <Box
                  key={title}
                  as="th"
                  borderBottom="solid 1px $border"
                  color="$text"
                  px="16px"
                  py="0"
                  scope="col"
                  styleVars={{ width }}
                  textAlign="left"
                  typography="body700"
                  w="var(--width)"
                  whiteSpace="nowrap"
                >
                  {title}
                </Box>
              ))}
            </Box>
          </thead>
          <tbody>
            {rows.map(({ cells, href }, row) => (
              <Box
                key={row}
                _hover={{ bg: href ? '$gray100' : 'transparent' }}
                as="tr"
                cursor={href ? 'pointer' : 'auto'}
                h="48px"
                onClick={href ? follow : undefined}
              >
                {cells.map((cell, index) => (
                  <Box
                    key={index}
                    as="td"
                    borderBottom="solid 1px $borderLight"
                    color="$text"
                    overflowWrap="anywhere"
                    px="16px"
                    py={roomy ? '12px' : '8px'}
                    typography="body"
                    whiteSpace="pre-line"
                    wordBreak="keep-all"
                  >
                    {index === 0 ? linked(href, cell) : cell}
                  </Box>
                ))}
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
        {rows.map(({ badge, href, note, title }, row) => (
          <VStack
            key={row}
            alignItems="flex-start"
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            cursor={href ? 'pointer' : 'auto'}
            gap="6px"
            onClick={href ? follow : undefined}
            p="16px"
          >
            <Text
              color="$title"
              overflowWrap="anywhere"
              typography="body600"
              whiteSpace="pre-line"
            >
              {linked(href, title)}
            </Text>
            <Text color="$caption" typography="caption">
              <WholeDays>{note}</WholeDays>
            </Text>
            {badge}
          </VStack>
        ))}
      </VStack>
    </>
  )
}
