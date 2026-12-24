'use client'

import { VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Asks before something that people may not expect. */
export function Question({
  busy = false,
  cancel,
  children,
  confirm,
  danger = false,
  onClose,
  onConfirm,
  title,
}: {
  busy?: boolean
  cancel: string
  children: ReactNode
  confirm: string
  danger?: boolean
  onClose: () => void
  onConfirm: () => void
  title: string
}) {
  return (
    <Modal
      describedBy="board-question"
      onClose={onClose}
      role="alertdialog"
      title={title}
    >
      <VStack gap="16px" id="board-question">
        {children}
      </VStack>
      <ModalActions>
        <Cancel>{cancel}</Cancel>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={onConfirm}
          variant={danger ? 'danger' : 'primary'}
        >
          {confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}
