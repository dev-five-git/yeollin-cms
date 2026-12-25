'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { OffButton } from '@/components/common/OffButton'
import { SelectField } from '@/components/common/SelectField'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  deliveriesQuery,
  type Delivery,
  type DeliveryConditions,
  type DeliveryStatus,
  sendAgain,
  type Webhook,
  WebhookError,
  webhookKey,
} from './api'
import { DeliveryRows } from './DeliveryRows'
import { eventName } from './webhook-events'
import type { WebhooksText } from './webhooks-text'

/** What was sent to one webhook, and what became of it. Figma: 10:40758. */
export function DeliveryHistory({
  onSelect,
  selected,
  text,
  webhooks,
}: {
  onSelect: (id: string) => void
  selected: Webhook
  text: WebhooksText
  webhooks: Webhook[]
}) {
  const locale = useLocale()
  const words = listText(locale)
  const client = useQueryClient()
  const [conditions, setConditions] = useState<DeliveryConditions>({
    page: 1,
    pageSize: PAGE_SIZES[0],
    status: '',
    webhookId: selected.id,
  })
  const [sending, setSending] = useState('')
  const { data, error, isPlaceholderData, refetch } = useQuery(
    deliveriesQuery(conditions),
  )
  const total = data?.total ?? 0

  /** Other conditions start at the first page again. */
  const change = (next: Partial<DeliveryConditions>) =>
    setConditions({ ...conditions, page: 1, ...next })
  // Someone chose another one in the list above.
  if (conditions.webhookId !== selected.id) change({ webhookId: selected.id })

  const lastPage = Math.max(1, Math.ceil(total / conditions.pageSize))
  if (data && !isPlaceholderData && conditions.page > lastPage) {
    setConditions({ ...conditions, page: lastPage })
  }

  const again = async ({ id }: Delivery) => {
    if (sending) return
    setSending(id)
    try {
      await sendAgain(id)
    } catch (cause) {
      const code = cause instanceof WebhookError ? cause.code : ''
      const reasons: Record<string, string> = {
        EVENT_GONE: text.sendGone,
        EVENT_NOT_CHOSEN: text.sendNotChosen,
        WEBHOOK_OFF: text.sendOff,
      }
      // If it has not failed any more, someone else was faster.
      if (code !== 'NOT_FAILED') {
        showToast(reasons[code] ?? text.sendAgainFailed, 'error')
      }
    }
    await client.invalidateQueries({ queryKey: webhookKey })
    setSending('')
  }

  const againButton = (delivery: Delivery) => {
    if (
      delivery.status !== 'dead_letter' ||
      delivery.failure === 'not_sent' ||
      !eventName(delivery.eventName, locale)
    ) {
      return null
    }
    // It would only stop again.
    const reason = !selected.enabled
      ? text.sendOff
      : !selected.eventNames.includes(delivery.eventName)
        ? text.sendNotChosen
        : selected.needsSecret
          ? text.sendNoSecret
          : undefined
    if (reason) {
      return (
        <OffButton
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={16} />}
          reason={reason}
        >
          {text.sendAgain}
        </OffButton>
      )
    }
    return (
      <Button
        aria-busy={sending === delivery.id}
        disabled={Boolean(sending)}
        icon={
          <Flex color="$caption">
            <ArrowCounterClockwiseIcon aria-hidden="true" size={16} />
          </Flex>
        }
        onClick={() => void again(delivery)}
        size="sm"
        variant="secondary"
      >
        {text.sendAgain}
      </Button>
    )
  }

  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={text.history.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data && total === 0 && !isPlaceholderData ? (
      conditions.status ? (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button onClick={() => change({ status: '' })} variant="secondary">
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage
          icon={<FolderIcon size={24} />}
          title={text.history.empty}
        />
      )
    ) : null

  return (
    <VStack as="section" gap="16px" pt="16px">
      <Flex
        alignItems={['stretch', 'center']}
        flexDirection={['column', 'row']}
        gap="12px"
      >
        <Text as="h2" color="$title" flex="1" m="0" typography="h2">
          {text.history.title}
        </Text>
        <Flex gap={['8px', '12px']}>
          <Box flex={['1', '0 0 220px']} minW="0">
            <SelectField
              hideLabel
              id="history-webhook"
              label={text.history.webhook}
              onChange={onSelect}
              options={webhooks.map(({ id, name }) => ({
                label: text.history.of(name),
                value: id,
              }))}
              value={selected.id}
            />
          </Box>
          <Box flex={['0 0 128px', '0 0 140px']}>
            <SelectField
              hideLabel
              id="history-result"
              label={text.history.result}
              onChange={(status) =>
                change({ status: status as '' | DeliveryStatus })
              }
              options={[
                { label: text.history.all, value: '' },
                ...(['delivered', 'dead_letter', 'pending'] as const).map(
                  (status) => ({ label: text.results[status], value: status }),
                ),
              ]}
              value={conditions.status}
            />
          </Box>
        </Flex>
      </Flex>
      {total > 0 && (
        <Flex display={['flex', 'none']} justifyContent="flex-end">
          <Text color="$caption" typography="caption">
            {words.total(total)}
          </Text>
        </Flex>
      )}
      {message ? (
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
        >
          {message}
        </Box>
      ) : (
        <Box
          aria-busy={!data || isPlaceholderData}
          aria-label={data ? undefined : words.loading}
          opacity={isPlaceholderData ? 0.6 : 1}
        >
          <DeliveryRows
            againButton={againButton}
            rows={data?.deliveries}
            text={text}
          />
        </Box>
      )}
      {total > 0 && (
        <ListPages
          onChange={(page) => change({ page })}
          onPageSize={(pageSize) => change({ pageSize })}
          page={conditions.page}
          pageSize={conditions.pageSize}
          total={total}
        />
      )}
    </VStack>
  )
}
