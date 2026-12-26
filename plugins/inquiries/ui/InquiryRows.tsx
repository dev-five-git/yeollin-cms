'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import {
  CellText,
  type EntryColumn,
  EntryLink,
  EntryTable,
  SkeletonLine,
} from '@/components/list/EntryTable'
import { timeAt } from '@/lib/days'

import { inquiryAddress, type InquiryPage, type InquiryRow } from './api'
import type { InquiriesText } from './inquiries-text'
import { personName, STATE_TONES } from './words'

/** A table, or cards on mobile. Figma: 10:34613 and 124:181334. */
export function InquiryRows({
  data,
  text,
  timeZone,
  ...list
}: {
  /** Nothing while they load. */
  data?: InquiryPage
  empty: ReactNode
  failed: boolean
  filtered: boolean
  onClear: () => void
  onRetry: () => void
  stale: boolean
  text: InquiriesText
  timeZone: string
}) {
  const { columns: words } = text
  const total = data?.total ?? 0
  const assignee = (username: string) =>
    personName(username, data?.people ?? {}, text)

  const title = (inquiry: InquiryRow) => (
    <EntryLink href={inquiryAddress(inquiry.id)}>{inquiry.title}</EntryLink>
  )
  const state = (inquiry: InquiryRow) => (
    <>
      <Badge tone={STATE_TONES[inquiry.state]}>
        {text.states[inquiry.state]}
      </Badge>
      {inquiry.mailFailed && (
        <Flex alignItems="center" color="$error" gap="4px">
          <WarningCircleIcon aria-hidden="true" size={16} />
          <Text typography="caption600" whiteSpace="nowrap">
            {text.mailFailed}
          </Text>
        </Flex>
      )}
    </>
  )

  const columns: EntryColumn<InquiryRow>[] = [
    {
      cell: (inquiry) => (
        <VStack gap="2px">
          {title(inquiry)}
          <Text
            color="$caption"
            overflow="hidden"
            textOverflow="ellipsis"
            typography="caption"
            whiteSpace="nowrap"
          >
            {inquiry.name}
          </Text>
        </VStack>
      ),
      key: 'title',
      title: words.title,
    },
    {
      cell: (inquiry) => (
        <VStack alignItems="flex-start" gap="2px">
          {state(inquiry)}
        </VStack>
      ),
      key: 'state',
      title: words.state,
      width: '140px',
    },
    {
      cell: (inquiry) => (
        <CellText muted>
          {inquiry.assignee === null ? '-' : assignee(inquiry.assignee)}
        </CellText>
      ),
      key: 'assignee',
      title: words.assignee,
      width: '140px',
    },
    {
      cell: ({ createdAt }) => (
        <CellText>{timeAt(createdAt, timeZone)}</CellText>
      ),
      key: 'received',
      sorted: true,
      title: words.received,
      width: '160px',
    },
  ]

  return (
    <EntryTable
      {...list}
      addressOf={inquiryAddress}
      card={(inquiry) => (
        <>
          {title(inquiry)}
          <Text
            color="$caption"
            overflowWrap="anywhere"
            typography="caption"
            wordBreak="keep-all"
          >
            {inquiry.name}
          </Text>
          <Text
            color="$caption"
            overflowWrap="anywhere"
            typography="caption"
            wordBreak="keep-all"
          >
            {timeAt(inquiry.createdAt, timeZone)}
            {inquiry.assignee !== null &&
              ` · ${text.lookedAfterBy(assignee(inquiry.assignee))}`}
          </Text>
          <Flex alignItems="center" flexWrap="wrap" gap="6px 10px">
            {state(inquiry)}
          </Flex>
        </>
      )}
      cardSkeleton={
        <>
          <SkeletonLine typography="body600" width="180px" />
          <SkeletonLine typography="caption" width="48px" />
          <SkeletonLine typography="caption" width="200px" />
        </>
      }
      columns={columns}
      entries={data?.inquiries}
      label={text.title}
      minW="720px"
      nameOf={(inquiry) => inquiry.title}
      none={text.none}
      rowHeight="64px"
      total={total}
      totalText={text.total(total)}
    />
  )
}
