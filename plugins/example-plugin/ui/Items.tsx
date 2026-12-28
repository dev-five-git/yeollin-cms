'use client'

import { Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { InfoRow, InfoTable } from '@/components/common/InfoTable'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { useLocale } from '@/lib/locale'

import { exampleText } from './example-text'

interface Item {
  createdAt: string
  description?: string
  id: string
  name: string
}

const itemsQuery = queryOptions({
  queryFn: async (): Promise<Item[]> => {
    const response = await fetch('/api/example-plugin/items')
    if (!response.ok) throw new Error(`The items answered ${response.status}`)
    return response.json()
  },
  queryKey: ['example-items'],
})

/** Shows what the API of the plugin answers. */
export function Items() {
  const text = exampleText(useLocale()).items
  const { data, error, refetch } = useQuery(itemsQuery)
  return (
    <PageBody title={text.title}>
      <Card>
        {error && !data ? (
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
              {text.retry}
            </Button>
          </ListMessage>
        ) : data ? (
          <InfoTable>
            {data.map(({ createdAt, description, id, name }) => (
              <InfoRow key={id} label={name}>
                <VStack gap="2px">
                  {description && <Text>{description}</Text>}
                  <Text color="$caption" typography="caption">
                    {text.created(createdAt.slice(0, 10))}
                  </Text>
                </VStack>
              </InfoRow>
            ))}
          </InfoTable>
        ) : (
          <Skeleton height="96px" width="100%" />
        )}
      </Card>
    </PageBody>
  )
}
