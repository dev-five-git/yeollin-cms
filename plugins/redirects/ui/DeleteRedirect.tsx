'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { Redirect } from './api'
import type { RedirectsText } from './redirects-text'

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Figma: 238:67897 and 238:68007. */
export function DeleteRedirect({
  busy,
  onClose,
  onConfirm,
  redirect,
  text,
}: {
  busy: boolean
  onClose: () => void
  onConfirm: () => void
  redirect: Redirect
  text: RedirectsText
}) {
  return (
    <Modal
      describedBy="delete-redirect"
      onClose={onClose}
      role="alertdialog"
      title={text.deleteTitle}
    >
      <ModalBody id="delete-redirect">
        <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
          <Text color="$title" overflowWrap="anywhere" typography="body600">
            {redirect.sourcePath} → {redirect.destinationPath}
          </Text>
        </VStack>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.deleteEffect}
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
