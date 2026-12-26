'use client'

import { Flex, Text } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Card } from '@/components/common/Card'
import { HistoryTable } from '@/components/common/HistoryTable'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { nameOf, type Names } from '@/lib/names'
import { siteLanguagesQuery } from '@/lib/site'

import type { MemberDetail } from './api'
import type { DetailText } from './detail-text'

/** What someone has agreed to, and refused. Figma: 292:154535 and 292:154949. */
export function ConsentsCard({
  detail: { consents, missingConsents },
  timeZone,
  words,
}: {
  detail: MemberDetail
  timeZone: string
  words: DetailText
}) {
  const locale = useLocale()
  const owner = useQuery(siteLanguagesQuery).data?.[0] ?? 'ko'
  const text = words.consents
  const { columns } = text
  const called = (names: Names) => nameOf(names, locale, owner) || '-'
  // It is not again for someone who came from a file or was never asked.
  const again = missingConsents.every(({ names }) =>
    consents.some((consent) => called(consent.names) === called(names)),
  )
  return (
    <Card gap="12px" title={text.title}>
      {missingConsents.length > 0 && (
        <Alert
          description={again ? text.missingTextAgain : text.missingText}
          title={text.missing(
            missingConsents.map(
              ({ names, version }) => `${called(names)} v${version}`,
            ),
          )}
          tone="info"
        />
      )}
      {consents.length === 0 ? (
        <Text color="$caption" typography="body">
          {text.empty}
        </Text>
      ) : (
        <HistoryTable
          columns={[
            { title: columns.document },
            { title: columns.decision, width: '100px' },
            { title: columns.time, width: '180px' },
            { title: columns.version, width: '120px' },
          ]}
          label={text.title}
          minW="520px"
          rows={consents.map(({ decidedAt, decision, names, version }) => {
            const badge = (
              <Badge tone={decision === 'agreed' ? 'success' : 'neutral'}>
                {text.decisions[decision]}
              </Badge>
            )
            const time = timeAt(decidedAt, timeZone)
            const title = called(names)
            return {
              badge,
              cells: [
                title,
                <Flex key="decision">{badge}</Flex>,
                time,
                `v${version}`,
              ],
              note: `${time} · v${version}`,
              title,
            }
          })}
        />
      )}
    </Card>
  )
}
