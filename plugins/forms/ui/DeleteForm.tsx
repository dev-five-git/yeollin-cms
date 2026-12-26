'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { Form } from './api'
import type { FormText } from './form-text'

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Figma: 237:58719 and 237:58846. */
export function DeleteForm({
  busy,
  form,
  onClose,
  onConfirm,
  text,
}: {
  busy: boolean
  form: Form
  onClose: () => void
  onConfirm: () => void
  text: FormText
}) {
  return (
    <Modal
      describedBy="delete-form"
      onClose={onClose}
      role="alertdialog"
      title={text.deleteTitle}
    >
      <ModalBody id="delete-form">
        <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
          <Text color="$title" overflowWrap="anywhere" typography="body600">
            {form.name}
          </Text>
        </VStack>
        {form.submissionCount > 0 && (
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.deleteResponses(form.submissionCount)}
          </Text>
        )}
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
