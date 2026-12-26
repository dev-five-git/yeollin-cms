'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { Fragment, type ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import {
  CellText,
  type EntryColumn,
  EntryLink,
  EntryTable,
  SkeletonLine,
} from '@/components/list/EntryTable'
import type { Selection } from '@/components/list/use-selection'
import { columnWidth, LIST_WIDTH } from '@/lib/column-width'
import { timeAt } from '@/lib/days'

import { memberAddress, type MemberPage, type MemberRow } from './api'
import type { MembersText } from './members-text'
import { belowName, kindTone, loginsOf, phoneText, STATUS_TONES } from './words'

/** What a card tells, in lines that only end between two parts. */
function Parts({ children }: { children: (false | null | string)[] }) {
  const parts = children.filter((part) => typeof part === 'string')
  if (parts.length === 0) return null
  return (
    <Text color="$caption" display="block" typography="caption">
      {parts.map((part, index) => (
        <Fragment key={part}>
          <Box
            as="span"
            display="inline-block"
            maxW="100%"
            overflowWrap="anywhere"
          >
            {index < parts.length - 1 ? `${part} ·` : part}
          </Box>{' '}
        </Fragment>
      ))}
    </Text>
  )
}

/** A table, or cards on mobile. Figma: 36:28902, 10:33413, and 292:150474. */
export function MemberRows({
  data,
  left,
  selection,
  text,
  timeZone,
  ...list
}: {
  /** Nothing while they load. */
  data?: MemberPage
  empty: ReactNode
  failed: boolean
  filtered: boolean
  /** Those who have left. */
  left: boolean
  onClear: () => void
  onRetry: () => void
  selection?: Selection<MemberRow>
  stale: boolean
  text: MembersText
  timeZone: string
}) {
  const { kinds = [], services = false, usernames = 'chosen' } = data ?? {}
  const { columns: words } = text
  const day = (value: string | null) =>
    value ? timeAt(value, timeZone).slice(0, 10) : '-'
  const kindOf = (id: string) => kinds.find((kind) => kind.id === id)

  const name = (member: MemberRow) => (
    <EntryLink href={memberAddress(member.id)}>
      {member.name ?? (
        <Text color="$caption" typography="body">
          {text.nameless}
        </Text>
      )}
    </EntryLink>
  )
  const status = (member: MemberRow) => (
    <Badge tone={STATUS_TONES[member.status]}>
      {text.statuses[member.status]}
    </Badge>
  )
  const kindBadge = ({ kindId }: MemberRow) => {
    const kind = kindOf(kindId)
    return kind && <Badge tone={kindTone(kinds, kindId)}>{kind.name}</Badge>
  }
  const loginNames = (member: MemberRow) => {
    const [first, ...rest] = loginsOf(member, usernames, text)
    return { all: [first, ...rest].join(', '), first, rest: rest.length }
  }

  const withKinds = kinds.length > 1
  /** With fewer columns the name takes as much as the email. */
  const full = services || withKinds || left
  const columns: EntryColumn<MemberRow>[] = [
    {
      cell: (member) => {
        const below = belowName(member, usernames, text)
        return (
          <Flex flexDirection="column" gap="2px">
            {name(member)}
            {below && (
              <Text
                color="$caption"
                overflow="hidden"
                textOverflow="ellipsis"
                typography="caption"
                whiteSpace="nowrap"
              >
                {below}
              </Text>
            )}
          </Flex>
        )
      },
      key: 'name',
      title: words.name,
      width: full ? columnWidth(140, 220) : undefined,
    },
    {
      cell: ({ email }) => <CellText>{email ?? '-'}</CellText>,
      key: 'email',
      title: words.email,
    },
    ...(left
      ? [
          {
            cell: ({ leftAt }: MemberRow) => <CellText>{day(leftAt)}</CellText>,
            key: 'left',
            sorted: true,
            title: words.left,
            width: '130px',
          },
          {
            cell: ({ eraseOn }: MemberRow) => (
              <CellText>{eraseOn ?? '-'}</CellText>
            ),
            key: 'eraseOn',
            title: words.eraseOn,
            width: '130px',
          },
        ]
      : [
          ...(services
            ? [
                {
                  cell: (member: MemberRow) => {
                    const { all, first, rest } = loginNames(member)
                    return (
                      <Flex alignItems="center" gap="4px" title={all}>
                        <Badge>{first}</Badge>
                        {rest > 0 && (
                          <Text
                            color="$caption"
                            typography="caption"
                            whiteSpace="nowrap"
                          >
                            {text.more(rest)}
                          </Text>
                        )}
                      </Flex>
                    )
                  },
                  key: 'login',
                  title: words.login,
                  width: columnWidth(124, 130),
                },
              ]
            : []),
          ...(withKinds
            ? [
                {
                  cell: (member: MemberRow) => <Flex>{kindBadge(member)}</Flex>,
                  key: 'kind',
                  title: words.kind,
                  width: columnWidth(100, 110),
                },
              ]
            : []),
        ]),
    {
      cell: ({ phone }) => (
        <CellText>{phone ? phoneText(phone) : '-'}</CellText>
      ),
      key: 'phone',
      title: words.phone,
      width: full ? columnWidth(136, 150) : '180px',
    },
    {
      cell: (member) => <Flex>{status(member)}</Flex>,
      key: 'status',
      title: words.status,
      width: full ? '100px' : '120px',
    },
    {
      cell: ({ joinedAt }) => <CellText>{day(joinedAt)}</CellText>,
      key: 'joined',
      sorted: !left,
      title: words.joined,
      width: full ? columnWidth(116, 120) : '140px',
    },
  ]

  return (
    <EntryTable
      {...list}
      addressOf={memberAddress}
      card={(member) => {
        const below = belowName(member, usernames, text)
        const { all } = loginNames(member)
        const phone = member.phone && phoneText(member.phone)
        return (
          <>
            {name(member)}
            {below && (
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {below}
              </Text>
            )}
            <Box>
              <Parts>
                {[
                  member.email,
                  !left && services && text.loginShort(all),
                  phone,
                  !left && day(member.joinedAt),
                ]}
              </Parts>
              {left && (
                <Parts>
                  {[
                    text.leftShort(day(member.leftAt)),
                    member.eraseOn && text.eraseOnShort(member.eraseOn),
                  ]}
                </Parts>
              )}
            </Box>
            <Flex alignItems="center" flexWrap="wrap" gap="6px 10px">
              {!left && withKinds && kindBadge(member)}
              {status(member)}
            </Flex>
          </>
        )
      }}
      cardSkeleton={
        <>
          <SkeletonLine typography="body600" width="80px" />
          <SkeletonLine typography="caption" width="60px" />
          <SkeletonLine typography="caption" width="240px" />
        </>
      }
      columns={columns}
      entries={data?.members}
      label={text.title}
      minW={full ? `${LIST_WIDTH}px` : '760px'}
      nameOf={(member) =>
        member.name ?? member.username ?? member.email ?? text.nameless
      }
      none={text.none}
      rowHeight="64px"
      selection={selection}
      total={data?.total ?? 0}
      totalText={text.total(data?.total ?? 0)}
    />
  )
}
