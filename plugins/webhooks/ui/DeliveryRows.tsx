'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import type { Delivery } from './api'
import { noteOf, TONES } from './delivery-words'
import { eventName } from './webhook-events'
import type { WebhooksText } from './webhooks-text'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

const head = {
  ...cell,
  borderColor: '$border',
  color: '$text',
  typography: 'body700',
} as const

const LOADING_ROWS = [0, 1, 2]

/** A table, or cards on mobile. */
export function DeliveryRows({
  againButton,
  rows,
  text,
}: {
  /** Nothing for a delivery that nobody can send again. */
  againButton: (delivery: Delivery) => ReactNode
  /** Nothing while they load. */
  rows?: Delivery[]
  text: WebhooksText
}) {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const nameOf = (delivery: Delivery) =>
    eventName(delivery.eventName, locale) ?? text.oldEvent
  const result = ({ status }: Delivery) => (
    <Badge tone={TONES[status]}>{text.results[status]}</Badge>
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
          aria-label={text.history.title}
          as="table"
          borderCollapse="collapse"
          minW="700px"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box
                {...head}
                as="th"
                scope="col"
                w={['160px', null, null, '180px']}
              >
                {text.columns.time}
              </Box>
              <Box {...head} as="th" scope="col">
                {text.columns.event}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['108px', null, null, '120px']}
              >
                {text.columns.result}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['196px', null, null, '220px']}
              >
                {text.columns.note}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w="140px"
              />
            </Box>
          </thead>
          <tbody>
            {!rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="49px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((delivery) => (
              <Box
                key={delivery.id}
                as="tr"
                color="$text"
                h="49px"
                typography="body"
              >
                <Box {...cell} as="td" whiteSpace="nowrap">
                  {timeAt(delivery.createdAt, timeZone)}
                </Box>
                <Box {...cell} as="td">
                  {nameOf(delivery)}
                </Box>
                <Box {...cell} as="td">
                  <Flex>{result(delivery)}</Flex>
                </Box>
                <Box {...cell} as="td" wordBreak="keep-all">
                  {noteOf(delivery, text)}
                </Box>
                <Box {...cell} as="td">
                  <Flex justifyContent="flex-end">{againButton(delivery)}</Flex>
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
            <Box key={row} as="li" h="106px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((delivery) => {
          const again = againButton(delivery)
          return (
            <VStack
              key={delivery.id}
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="6px"
              p="16px"
            >
              <Text color="$title" typography="body600">
                {timeAt(delivery.createdAt, timeZone)}
              </Text>
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {nameOf(delivery)} · {noteOf(delivery, text)}
              </Text>
              <Flex>{result(delivery)}</Flex>
              {again && <Flex pt="4px">{again}</Flex>}
            </VStack>
          )
        })}
      </VStack>
    </>
  )
}
