import { Box, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { WholeDays } from '@/components/common/WholeDays'

export interface HistoryRow {
  badge: ReactNode
  /** Below the title on mobile. */
  note: string
  /** In the order of the columns, with the badge in its place. */
  cells: ReactNode[]
  title: string
}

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
            {rows.map(({ cells }, row) => (
              <Box key={row} as="tr" h="48px">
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
                    {cell}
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
        {rows.map(({ badge, note, title }, row) => (
          <VStack
            key={row}
            alignItems="flex-start"
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="6px"
            p="16px"
          >
            <Text
              color="$title"
              overflowWrap="anywhere"
              typography="body600"
              whiteSpace="pre-line"
            >
              {title}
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
