'use client'

import { Box, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  changeWebhook,
  deleteWebhook,
  type Webhook,
  WebhookError,
  webhookKey,
  webhooksQuery,
} from './api'
import { DeleteWebhook } from './DeleteWebhook'
import { DeliveryHistory } from './DeliveryHistory'
import { chosenOf } from './webhook-events'
import { WebhookDialog } from './WebhookDialog'
import { WebhookRows } from './WebhookRows'
import { webhooksText } from './webhooks-text'

/** Which services hear of what, and whether it reached them. Figma: SY-03 (10:40751). */
export function Webhooks() {
  const locale = useLocale()
  const text = webhooksText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  const { data, error, refetch } = useQuery(webhooksQuery)
  const [chosen, setChosen] = useState('')
  const [editing, setEditing] = useState<{
    turningOn?: boolean
    webhook?: Webhook
  } | null>(null)
  const [deleting, setDeleting] = useState<Webhook | null>(null)
  const [busy, setBusy] = useState(false)
  /** Switches that show already what the server is still to confirm. */
  const [switched, setSwitched] = useState<Record<string, boolean>>({})

  const webhooks = data?.map((webhook) => ({
    ...webhook,
    enabled: switched[webhook.id] ?? webhook.enabled,
  }))
  // The first one to begin with, or after the chosen one was deleted.
  const selected = webhooks?.find(({ id }) => id === chosen) ?? webhooks?.[0]

  const reload = () => client.invalidateQueries({ queryKey: webhookKey })

  const use = async (webhook: Webhook, enabled: boolean) => {
    const { eventNames, id } = webhook
    if (id in switched) return
    // It would have nothing to send.
    if (enabled && chosenOf(eventNames).length === 0) {
      return setEditing({ turningOn: true, webhook })
    }
    setSwitched((current) => ({ ...current, [id]: enabled }))
    try {
      await changeWebhook(id, { enabled })
      showToast(text.saved)
    } catch (cause) {
      if (cause instanceof WebhookError && cause.status === 404) {
        showToast(text.gone, 'info')
      } else {
        showToast(text.saveFailed, 'error')
      }
    }
    await reload()
    setSwitched(({ [id]: _, ...others }) => others)
  }

  const remove = async () => {
    if (!deleting || busy) return
    setBusy(true)
    try {
      await deleteWebhook(deleting.id).catch((cause: unknown) => {
        // Someone else was faster.
        if (!(cause instanceof WebhookError && cause.status === 404)) {
          throw cause
        }
      })
      await reload()
      showToast(text.deleted)
    } catch {
      showToast(text.deleteFailed, 'error')
    }
    setBusy(false)
    setDeleting(null)
  }

  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => setEditing({})}
    >
      {text.add}
    </Button>
  )

  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data?.length === 0 ? (
      <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
        {addButton}
      </ListMessage>
    ) : null

  return (
    <PageBody action={addButton} title={text.title}>
      <VStack gap="16px" mt={['0', '-8px']}>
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
            aria-busy={!webhooks}
            aria-label={webhooks ? undefined : words.loading}
          >
            <WebhookRows
              onDelete={setDeleting}
              onEdit={(webhook) => setEditing({ webhook })}
              onSelect={({ id }) => setChosen(id)}
              onUse={(webhook, enabled) => void use(webhook, enabled)}
              rows={webhooks}
              selected={selected?.id}
              text={text}
            />
          </Box>
        )}
        {webhooks && selected && (
          <DeliveryHistory
            onSelect={setChosen}
            selected={selected}
            text={text}
            webhooks={webhooks}
          />
        )}
      </VStack>
      {editing && (
        <WebhookDialog
          onClose={() => setEditing(null)}
          onGone={() => {
            setEditing(null)
            showToast(text.gone, 'info')
            void reload()
          }}
          onSaved={({ id }) => {
            showToast(editing.webhook ? text.saved : text.added)
            if (!editing.webhook) setChosen(id)
            setEditing(null)
            void reload()
          }}
          text={text}
          turningOn={editing.turningOn}
          webhook={editing.webhook}
        />
      )}
      {deleting && (
        <DeleteWebhook
          busy={busy}
          onClose={() => setDeleting(null)}
          onConfirm={() => void remove()}
          text={text}
          webhook={deleting}
        />
      )}
    </PageBody>
  )
}
