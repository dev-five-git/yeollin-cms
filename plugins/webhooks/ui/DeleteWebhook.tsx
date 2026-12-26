'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { Webhook } from './api'
import type { WebhooksText } from './webhooks-text'

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Only names the webhook, not its address. Figma: 238:69823 and 238:69971. */
export function DeleteWebhook({
  busy,
  onClose,
  onConfirm,
  text,
  webhook,
}: {
  busy: boolean
  onClose: () => void
  onConfirm: () => void
  text: WebhooksText
  webhook: Webhook
}) {
  return (
    <Modal
      describedBy="delete-webhook"
      onClose={onClose}
      role="alertdialog"
      title={text.deleteTitle}
    >
      <ModalBody id="delete-webhook">
        <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
          <Text color="$title" overflowWrap="anywhere" typography="body600">
            {webhook.name}
          </Text>
        </VStack>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.deleteEffect(webhook.deliveries)}
        </Text>
        <Text color="$caption" typography="caption">
          {text.undone}
        </Text>
      </ModalBody>
      <ModalActions>
        <CancelButton>{text.cancel}</CancelButton>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={onConfirm}
          variant="danger"
        >
          {text.delete}
        </Button>
      </ModalActions>
    </Modal>
  )
}
