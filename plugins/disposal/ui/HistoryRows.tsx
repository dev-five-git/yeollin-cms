'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { useQueries, useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'
import { cell, head } from '@/components/list/table'
import { accountNameQuery } from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import type { PastDisposal } from './api'
import type { DisposalText } from './disposal-text'

const LOADING_ROWS = [0, 1, 2]

/** What is gone, but never whose it was. Figma: 10:37696 and 124:183757. */
export function HistoryRows({
  message,
  rows,
  text,
  titles,
}: {
  /** In place of the rows. */
  message?: ReactNode
  /** Nothing while they load. */
  rows?: PastDisposal[]
  text: DisposalText
  /** What each kind is called now, for entries without a name. */
  titles: Record<string, string>
}) {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const words = text.history
  const people = [
    ...new Set((rows ?? []).flatMap(({ actor }) => (actor ? [actor] : []))),
  ]
  const names = useQueries({ queries: people.map(accountNameQuery) })
  const actorOf = ({ actor, byItself }: PastDisposal) => {
    if (byItself) return words.system
    if (!actor) return words.deletedAccount
    return names[people.indexOf(actor)]?.data ?? ''
  }
  const reasonOf = ({ detail, reason }: PastDisposal) =>
    detail ? `${text.reasons[reason]}: ${detail}` : text.reasons[reason]
  /** The plugin with the data may be gone by now. */
  const titleOf = ({ kind, title }: PastDisposal) =>
    title?.[locale] ?? titles[kind] ?? kind
  const badge = ({ byItself }: PastDisposal) => (
    <Badge tone={byItself ? 'neutral' : 'warning'}>
      {byItself ? words.byItself : words.byAdministrator}
    </Badge>
  )
  // Nothing about a line is its own, so its place has to do.
  const keyed = rows?.map((row, index) => ({ key: `${row.at}-${index}`, row }))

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
          aria-label={text.tabs.history}
          as="table"
          borderCollapse="collapse"
          minW="820px"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box
                {...head}
                aria-sort="descending"
                as="th"
                scope="col"
                w={['160px', null, null, '200px']}
              >
                <Flex alignItems="center" gap="4px">
                  {words.time}
                  <Flex color="$link">
                    <ArrowDownIcon aria-hidden="true" size={16} />
                  </Flex>
                </Flex>
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['140px', null, null, '180px']}
              >
                {text.kind}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                textAlign="right"
                w={['80px', null, null, '100px']}
              >
                {words.items}
              </Box>
              <Box {...head} as="th" scope="col">
                {text.reason}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['130px', null, null, '160px']}
              >
                {words.how}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['120px', null, null, '140px']}
              >
                {words.actor}
              </Box>
            </Box>
          </thead>
          <tbody>
            {message && (
              <tr>
                <Box as="td" colSpan={6} p="0">
                  {message}
                </Box>
              </tr>
            )}
            {!message &&
              !rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="56px">
                  <Box {...cell} as="td" colSpan={6}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {!message &&
              keyed?.map(({ key, row }) => (
                <Box key={key} as="tr" color="$text" h="56px" typography="body">
                  <Box {...cell} as="td" whiteSpace="nowrap">
                    {timeAt(row.at, timeZone)}
                  </Box>
                  <Box {...cell} as="td" wordBreak="keep-all">
                    {titleOf(row)}
                  </Box>
                  <Box {...cell} as="td" textAlign="right">
                    {row.items.toLocaleString()}
                  </Box>
                  <Box
                    {...cell}
                    as="td"
                    overflowWrap="anywhere"
                    wordBreak="keep-all"
                  >
                    {reasonOf(row)}
                  </Box>
                  <Box {...cell} as="td">
                    <Flex>{badge(row)}</Flex>
                  </Box>
                  <Box
                    {...cell}
                    as="td"
                    overflowWrap="anywhere"
                    wordBreak="keep-all"
                  >
                    {actorOf(row)}
                  </Box>
                </Box>
              ))}
          </tbody>
        </Box>
      </Box>

      {message ? (
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          display={['block', 'none']}
        >
          {message}
        </Box>
      ) : (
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
              <Box key={row} as="li" h="111px">
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {keyed?.map(({ key, row }) => (
            <VStack
              key={key}
              alignItems="flex-start"
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="6px"
              p="16px"
            >
              <Text color="$title" typography="body600">
                {timeAt(row.at, timeZone)}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
                wordBreak="keep-all"
              >
                {[
                  `${text.kind} ${titleOf(row)}`,
                  words.itemsOf(row.items),
                  reasonOf(row),
                  `${words.actor} ${actorOf(row)}`,
                ].join(' · ')}
              </Text>
              {badge(row)}
            </VStack>
          ))}
        </VStack>
      )}
    </>
  )
}
