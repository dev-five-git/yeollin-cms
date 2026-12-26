import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { WholeDays } from '@/components/common/WholeDays'
import { timeAt } from '@/lib/days'

import type { MemberDetail } from './api'
import type { DetailText } from './detail-text'
import type { MembersText } from './members-text'
import { phoneText } from './words'

/** What is known about someone since joining. Figma: 10:33731 and 48:27888. */
export function InfoCard({
  detail: {
    ageCheckedAt,
    kind,
    kinds,
    left,
    logins,
    member,
    people,
    registered,
  },
  onChangeKind,
  text,
  timeZone,
  words,
}: {
  detail: MemberDetail
  onChangeKind: () => void
  text: MembersText
  timeZone: string
  words: DetailText
}) {
  const { columns } = text
  const day = (time: string) => timeAt(time, timeZone).slice(0, 10)
  const joined = day(member.joinedAt)
  const rows: { action?: ReactNode; label: string; value: string }[] = [
    ...(member.username
      ? [{ label: columns.username, value: member.username }]
      : []),
    ...(logins.length > 0
      ? [
          {
            label: words.columns.logins,
            value: logins
              .map(({ connectedAt, provider }) =>
                words.connected(text.services[provider], day(connectedAt)),
              )
              .join('\n'),
          },
        ]
      : []),
    ...(kinds.length > 1
      ? [
          {
            action: !left && (
              <Button
                aria-haspopup="dialog"
                aria-label={text.changeKind.title}
                onClick={onChangeKind}
                size="sm"
                variant="secondary"
              >
                {words.change}
              </Button>
            ),
            label: columns.kind,
            value: kind.name,
          },
        ]
      : []),
    { label: columns.name, value: member.name ?? '-' },
    { label: columns.email, value: member.email ?? '-' },
    {
      label: columns.phone,
      value: member.phone ? phoneText(member.phone) : '-',
    },
    {
      label: columns.joined,
      value: registered ? words.registered(joined) : joined,
    },
    {
      label: words.columns.age,
      value: ageCheckedAt ? words.ageChecked(day(ageCheckedAt)) : '-',
    },
    {
      label: columns.signedIn,
      value: member.signedInAt ? timeAt(member.signedInAt, timeZone) : '-',
    },
    ...(left
      ? [
          {
            label: words.columns.left,
            value:
              left.by === ''
                ? words.left.byGone(day(left.at))
                : left.by === null && left.byAdmin
                  ? // A restore only keeps that it was an administrator.
                    words.left.bySomeone(day(left.at))
                  : words.left.by(
                      day(left.at),
                      left.by ? (people[left.by] ?? left.by) : undefined,
                    ),
          },
        ]
      : []),
    ...(left?.reason
      ? [{ label: words.columns.leftReason, value: left.reason }]
      : []),
  ]
  return (
    <Card gap="8px" title={words.info}>
      <VStack as="dl" m="0">
        {rows.map(({ action, label, value }, index) => (
          <Flex
            key={label}
            alignItems="center"
            borderTop={index > 0 ? 'solid 1px $borderLight' : 'none'}
            gap="16px"
            py="10px"
          >
            <Text
              as="dt"
              color="$caption"
              flexShrink={0}
              typography="body"
              w="120px"
              wordBreak="keep-all"
            >
              {label}
            </Text>
            <Flex
              alignItems="center"
              as="dd"
              flex="1"
              gap="16px"
              m="0"
              minW="0"
            >
              <Text
                color="$text"
                flex="1"
                minW="0"
                overflowWrap="anywhere"
                typography="body"
                whiteSpace="pre-line"
                wordBreak="keep-all"
              >
                <WholeDays>{value}</WholeDays>
              </Text>
              {action}
            </Flex>
          </Flex>
        ))}
      </VStack>
    </Card>
  )
}
