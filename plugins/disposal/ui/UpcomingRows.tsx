'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import type { ReactNode } from 'react'

import { Button } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { cell, head } from '@/components/list/table'
import { useLocale } from '@/lib/locale'

import type { UpcomingDisposal } from './api'
import type { DisposalText } from './disposal-text'

const LOADING_ROWS = [0, 1, 2]

/** What goes when: a table, or cards on mobile. Figma: 10:37437 and 124:183622. */
export function UpcomingRows({
  afters,
  message,
  onErase,
  rows,
  text,
  titles,
}: {
  /** From when on each kind counts. */
  afters: Record<string, string>
  /** In place of the rows. */
  message?: ReactNode
  onErase: (line: UpcomingDisposal) => void
  /** Nothing while they load. */
  rows?: UpcomingDisposal[]
  text: DisposalText
  /** What each kind is called. */
  titles: Record<string, string>
}) {
  const locale = useLocale()
  const reason = ({ kind }: UpcomingDisposal) => text.over(afters[kind] ?? '')
  const eraseButton = (line: UpcomingDisposal) => (
    <Button
      aria-haspopup="dialog"
      aria-label={text.erase.labelOf(line.name[locale])}
      data-erase=""
      onClick={() => onErase(line)}
      size="sm"
      variant="secondary"
    >
      {text.erase.label}
    </Button>
  )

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
          aria-label={text.tabs.upcoming}
          as="table"
          borderCollapse="collapse"
          minW="574px"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col">
                {text.name}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['110px', null, null, '160px']}
              >
                {text.kind}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                // One line from 768px on, and half of what is left below that.
                w={['clamp(121px, 22.66vw - 24px, 150px)', null, null, 'auto']}
              >
                {text.reason}
              </Box>
              <Box
                {...head}
                aria-sort="ascending"
                as="th"
                scope="col"
                w={['130px', null, null, '200px']}
              >
                <Flex alignItems="center" gap="4px">
                  {text.on}
                  <Flex color="$link">
                    <ArrowUpIcon aria-hidden="true" size={16} />
                  </Flex>
                </Flex>
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w={['108px', null, null, '130px']}
              />
            </Box>
          </thead>
          <tbody>
            {message && (
              <tr>
                <Box as="td" colSpan={5} p="0">
                  {message}
                </Box>
              </tr>
            )}
            {!message &&
              !rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="56px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {!message &&
              rows?.map((line) => (
                <Box
                  key={line.id}
                  as="tr"
                  color="$text"
                  h="56px"
                  typography="body"
                >
                  <Box
                    {...cell}
                    as="td"
                    overflowWrap="anywhere"
                    wordBreak="keep-all"
                  >
                    {line.name[locale]}
                  </Box>
                  <Box {...cell} as="td" wordBreak="keep-all">
                    {titles[line.kind] ?? line.kind}
                  </Box>
                  <Box {...cell} as="td" wordBreak="keep-all">
                    {reason(line)}
                  </Box>
                  <Box {...cell} as="td" whiteSpace="nowrap">
                    {line.on}
                  </Box>
                  <Box {...cell} as="td">
                    <Flex justifyContent="flex-end">{eraseButton(line)}</Flex>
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
              <Box key={row} as="li" h="131px">
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {rows?.map((line) => (
            <VStack
              key={line.id}
              alignItems="flex-start"
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="6px"
              p="16px"
            >
              <Text
                color="$title"
                overflowWrap="anywhere"
                typography="body600"
                wordBreak="keep-all"
              >
                {line.name[locale]}
              </Text>
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {text.kind} {titles[line.kind] ?? line.kind} · {text.reason}{' '}
                {reason(line)} ·{' '}
                <Text as="span" whiteSpace="nowrap">
                  {line.on}
                </Text>
              </Text>
              {eraseButton(line)}
            </VStack>
          ))}
        </VStack>
      )}
    </>
  )
}
