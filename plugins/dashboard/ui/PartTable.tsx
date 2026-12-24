import { Box, Flex, Text, VStack } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'

import type { Bar, PartBars } from './bars'
import { type DashboardText, withUnit } from './dashboard-text'

interface PartTableProps {
  /** Of everything together. */
  bars: Bar[]
  /** What a row stands for, such as a week. */
  column: string
  locale: Locale
  parts: PartBars[]
  text: DashboardText
  title: string
  unit: string
}

/** What each part contributes, period by period. Figma: 137:52177, 137:54851. */
export function PartTable(props: PartTableProps) {
  const { bars, parts, text } = props
  const rows = [
    ...bars.map((bar, index) => ({
      count: bar.count,
      counts: parts.map((part) => part.bars[index].count),
      name: bar.period,
    })),
    {
      count: bars.reduce((sum, bar) => sum + bar.count, 0),
      counts: parts.map((part) => part.total),
      name: text.detail.total,
    },
  ]
  return (
    <>
      <Box display={['none', 'block']}>
        <Table {...props} rows={rows} />
      </Box>
      <Box display={['block', 'none']}>
        <Cards {...props} rows={rows} />
      </Box>
    </>
  )
}

interface Row {
  count: number
  /** In the order of the parts. */
  counts: number[]
  name: string
}

/** Only the numbers scroll if there is no room for every part. */
function Table({
  column,
  locale,
  parts,
  rows,
  text,
  title,
  unit,
}: PartTableProps & { rows: Row[] }) {
  const cell = { px: '16px', py: '14px' } as const
  const first = {
    ...cell,
    left: '0',
    pos: 'sticky',
    textAlign: 'left',
    whiteSpace: 'nowrap',
  } as const
  const number = { ...cell, textAlign: 'right' } as const
  return (
    <Box border="solid 1px $borderLight" borderRadius="12px" overflowX="auto">
      <Box
        aria-label={title}
        as="table"
        borderCollapse="separate"
        borderSpacing="0"
        w="100%"
      >
        <thead>
          <tr>
            <Box
              {...first}
              as="th"
              bg="$gray100"
              borderBottom="solid 1px $border"
              color="$text"
              scope="col"
              typography="body600"
            >
              {column}
            </Box>
            {[...parts.map(({ id, name }) => ({ id, name })), null].map(
              (part) => (
                <Box
                  {...number}
                  key={part?.id ?? ''}
                  as="th"
                  bg="$gray100"
                  borderBottom="solid 1px $border"
                  color="$text"
                  minW="96px"
                  scope="col"
                  typography="body600"
                  w="180px"
                  wordBreak="keep-all"
                >
                  {part?.name ?? text.detail.total}
                </Box>
              ),
            )}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ count, counts, name }, index) => {
            const last = index === rows.length - 1
            return (
              <tr key={name}>
                <Box
                  {...first}
                  as="th"
                  bg="$containerBackground"
                  borderBottom={last ? 'none' : 'solid 1px $borderLight'}
                  color={last ? '$title' : '$text'}
                  scope="row"
                  typography={last ? 'body600' : 'body'}
                >
                  {name}
                </Box>
                {counts.map((own, part) => (
                  <Box
                    {...number}
                    key={parts[part].id}
                    as="td"
                    borderBottom={last ? 'none' : 'solid 1px $borderLight'}
                    color={last ? '$title' : '$text'}
                    typography={last ? 'body600' : 'body'}
                    whiteSpace="nowrap"
                  >
                    {withUnit(own, unit, locale)}
                  </Box>
                ))}
                <Box
                  {...number}
                  as="td"
                  borderBottom={last ? 'none' : 'solid 1px $borderLight'}
                  color="$title"
                  typography="body600"
                  whiteSpace="nowrap"
                >
                  {withUnit(count, unit, locale)}
                </Box>
              </tr>
            )
          })}
        </tbody>
      </Box>
    </Box>
  )
}

function Cards({
  locale,
  parts,
  rows,
  title,
  unit,
}: PartTableProps & { rows: Row[] }) {
  return (
    <VStack aria-label={title} as="ul" gap="8px" listStyle="none" m="0" p="0">
      {rows.map(({ count, counts, name }) => (
        <VStack
          key={name}
          as="li"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="6px"
          p="16px"
        >
          <Flex gap="6px">
            <Text color="$title" flex="1" typography="body600">
              {name}
            </Text>
            <Text color="$title" typography="body600" whiteSpace="nowrap">
              {withUnit(count, unit, locale)}
            </Text>
          </Flex>
          <Text
            color="$caption"
            overflowWrap="anywhere"
            typography="caption"
            wordBreak="keep-all"
          >
            {counts
              .map(
                (own, part) =>
                  `${parts[part].name} ${own.toLocaleString(locale)}`,
              )
              .join(' · ')}
          </Text>
        </VStack>
      ))}
    </VStack>
  )
}
