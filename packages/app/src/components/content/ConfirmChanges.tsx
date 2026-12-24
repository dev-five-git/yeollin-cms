'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { NameList } from '@/components/common/NameList'

import type { ChangesQuestion } from './own-editor'

function Actions({
  cancel,
  confirm,
  onConfirm,
}: {
  cancel: string
  confirm: string
  onConfirm: () => void
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {cancel}
      </Button>
      <Button onClick={onConfirm}>{confirm}</Button>
    </ModalActions>
  )
}

/** Before changes reach visitors that nobody has to approve any more. Figma: 263:58866. */
export function ConfirmChanges({
  cancel,
  onClose,
  onConfirm,
  question: { confirm, name, note, title },
}: {
  cancel: string
  onClose: () => void
  onConfirm: () => void
  question: ChangesQuestion
}) {
  return (
    <Modal
      describedBy="confirm-changes"
      onClose={onClose}
      role="alertdialog"
      title={title}
    >
      <VStack gap="16px" id="confirm-changes">
        <NameList more={String} names={[name]} />
        <Text color="$text" typography="body" wordBreak="keep-all">
          {note}
        </Text>
      </VStack>
      <Actions cancel={cancel} confirm={confirm} onConfirm={onConfirm} />
    </Modal>
  )
}
