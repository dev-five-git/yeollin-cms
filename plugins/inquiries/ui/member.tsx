'use client'

import { Box, Flex } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery } from '@tanstack/react-query'

import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { HistoryTable } from '@/components/common/HistoryTable'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { timeAt } from '@/lib/days'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'
import type { PluginMember } from '@/lib/plugin-parts'
import { siteQuery } from '@/lib/site'

import {
  INQUIRIES_PATH,
  inquiriesQuery,
  inquiryAddress,
  NO_CONDITIONS,
} from './api'
import { inquiriesText } from './inquiries-text'
import { STATE_TONES } from './words'

const SHOWN = 3

/** What a member has asked lately. Figma: 292:170798 and 292:170896. */
const MemberCard: PluginMember['Card'] = ({ memberId }) => {
  const locale = useLocale()
  const text = inquiriesText(locale)
  const visit = useVisit()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, error, refetch } = useQuery({
    ...inquiriesQuery({ ...NO_CONDITIONS, memberId }, 1, SHOWN),
    placeholderData: undefined,
  })
  // Without the card it would look as if this member has never asked.
  if (error && !data) {
    return (
      <Card title={text.title}>
        <ListMessage
          failed
          icon={<WifiSlashIcon size={24} />}
          title={text.failed}
        >
          <Button
            icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
            onClick={() => void refetch()}
            variant="secondary"
          >
            {listText(locale).retry}
          </Button>
        </ListMessage>
      </Card>
    )
  }
  if (!data?.total) return null
  const { columns } = text
  return (
    <Card gap="12px" title={text.title}>
      <HistoryTable
        columns={[
          { title: columns.title },
          { title: columns.state, width: '100px' },
          { title: columns.received, width: '180px' },
        ]}
        label={text.title}
        minW="440px"
        rows={data.inquiries.map(({ createdAt, id, state, title }) => {
          const badge = (
            <Badge tone={STATE_TONES[state]}>{text.states[state]}</Badge>
          )
          const time = timeAt(createdAt, timeZone)
          return {
            badge,
            cells: [title, <Flex key="state">{badge}</Flex>, time],
            href: inquiryAddress(id),
            note: time,
            title,
          }
        })}
      />
      <Box>
        <Button
          onClick={() =>
            visit(
              `${INQUIRIES_PATH}?${new URLSearchParams({ member: memberId })}`,
            )
          }
          variant="secondary"
        >
          {text.everyInquiry}
        </Button>
      </Box>
    </Card>
  )
}

export const member: PluginMember = {
  Card: MemberCard,
  stays: {
    en: 'Inquiries stay until their own period is over.',
    ko: '1:1 문의는 문의의 보관 기간까지 남습니다.',
  },
}
