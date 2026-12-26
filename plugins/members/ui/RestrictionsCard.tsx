import { Flex, Text } from '@devup-ui/react'

import { Badge } from '@/components/common/Badge'
import { Card } from '@/components/common/Card'
import { HistoryTable } from '@/components/common/HistoryTable'

import type { MemberDetail } from './api'
import type { DetailText } from './detail-text'

/** When someone could not sign in, and why. Figma: 292:134607 and 292:134705. */
export function RestrictionsCard({
  detail: { people, restrictions },
  words,
}: {
  detail: MemberDetail
  words: DetailText
}) {
  const text = words.restrictions
  const { columns } = text
  const nameOf = (username: string) => people[username] ?? username
  return (
    <Card gap="12px" title={text.title}>
      {restrictions.length === 0 ? (
        <Text color="$caption" typography="body">
          {text.empty}
        </Text>
      ) : (
        <HistoryTable
          columns={[
            { title: columns.reason },
            { title: columns.status, width: '104px' },
            { title: columns.period, width: '216px' },
            { title: columns.by, width: '120px' },
          ]}
          label={text.title}
          minW="620px"
          roomy
          rows={restrictions.map(
            ({ createdBy, from, liftedBy, reason, status, until }) => {
              const badge = (
                <Badge tone={status === 'current' ? 'warning' : 'neutral'}>
                  {text.statuses[status]}
                </Badge>
              )
              const period = `${from} ~ ${until ?? text.endless}`
              const lifted = liftedBy && text.lifted(nameOf(liftedBy))
              return {
                badge,
                cells: [
                  reason,
                  <Flex key="status">{badge}</Flex>,
                  period,
                  [nameOf(createdBy), lifted].filter(Boolean).join('\n'),
                ],
                note: `${period} · ${nameOf(createdBy)}${lifted ? ` (${lifted})` : ''}`,
                title: reason,
              }
            },
          )}
        />
      )}
    </Card>
  )
}
