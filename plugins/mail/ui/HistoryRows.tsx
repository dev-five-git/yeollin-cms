'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { Badge, type BadgeProps } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'
import { cell, head, oneLine } from '@/components/list/table'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import type { MailStatus, SentMail } from './api'
import type { HistoryText } from './history-text'

const LOADING_ROWS = [0, 1, 2]
const TONES: Record<MailStatus, BadgeProps['tone']> = {
  failed: 'error',
  replaced: 'neutral',
  sending: 'info',
  sent: 'success',
}

/** More about the result, if there is anything to say. */
function noteOf({ attempts, reason, status }: SentMail, text: HistoryText) {
  if (status === 'sending') {
    return attempts > 0 ? text.trying(attempts + 1) : ''
  }
  // The other mail may have arrived, so why this one did not is of no use anymore.
  if (status === 'sent' || status === 'replaced' || !reason) return ''
  // Those that failed at once were of no use to try again.
  return attempts > 1
    ? `${text.reasons[reason]} · ${text.attempts(attempts)}`
    : text.reasons[reason]
}

/** A table, or cards on mobile. Figma: 10:36076 and 124:181925. */
export function HistoryRows({
  againButton,
  label,
  rows,
  text,
}: {
  /** Nothing for a mail that has no need for it. */
  againButton: (mail: SentMail) => ReactNode
  label: string
  /** Nothing while they load. */
  rows?: SentMail[]
  text: HistoryText
}) {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const templateOf = ({ template }: SentMail) =>
    template?.[locale] ?? text.oldTemplate
  const badge = ({ status }: SentMail) => (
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
          aria-label={label}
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
                w={['160px', null, null, '170px']}
              >
                <Flex alignItems="center" gap="4px">
                  {text.columns.time}
                  <Flex color="$link">
                    <ArrowDownIcon aria-hidden="true" size={16} />
                  </Flex>
                </Flex>
              </Box>
              <Box {...head} as="th" scope="col">
                {text.columns.recipient}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['140px', null, null, '170px']}
              >
                {text.columns.template}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['190px', null, null, '250px']}
              >
                {text.columns.result}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w={['160px', null, null, '250px']}
              />
            </Box>
          </thead>
          <tbody>
            {!rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="64px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((mail) => {
              const note = noteOf(mail, text)
              return (
                <Box
                  key={mail.id}
                  as="tr"
                  color="$text"
                  h="64px"
                  typography="body"
                >
                  <Box {...cell} as="td" whiteSpace="nowrap">
                    {timeAt(mail.createdAt, timeZone)}
                  </Box>
                  <Box {...cell} {...oneLine} as="td">
                    {mail.recipient}
                  </Box>
                  <Box {...cell} as="td" wordBreak="keep-all">
                    {templateOf(mail)}
                  </Box>
                  <Box {...cell} as="td">
                    <VStack alignItems="flex-start" gap="2px">
                      {badge(mail)}
                      {note && (
                        <Text
                          color="$caption"
                          typography="caption"
                          wordBreak="keep-all"
                        >
                          {note}
                        </Text>
                      )}
                    </VStack>
                  </Box>
                  <Box {...cell} as="td">
                    <Flex justifyContent="flex-end" textAlign="right">
                      {againButton(mail)}
                    </Flex>
                  </Box>
                </Box>
              )
            })}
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
        {rows?.map((mail) => {
          const note = noteOf(mail, text)
          const again = againButton(mail)
          return (
            <VStack
              key={mail.id}
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="6px"
              p="16px"
            >
              <Text color="$title" typography="body600">
                {timeAt(mail.createdAt, timeZone)}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {mail.recipient} · {templateOf(mail)}
              </Text>
              <Flex alignItems="center" flexWrap="wrap" gap="6px 8px">
                {badge(mail)}
                {note && (
                  <Text
                    color="$caption"
                    typography="caption"
                    wordBreak="keep-all"
                  >
                    {note}
                  </Text>
                )}
              </Flex>
              {again && (
                <Flex pt={mail.elsewhere || mail.notAgain ? '0' : '4px'}>
                  {again}
                </Flex>
              )}
            </VStack>
          )
        })}
      </VStack>
    </>
  )
}
