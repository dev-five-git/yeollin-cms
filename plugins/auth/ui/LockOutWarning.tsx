'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { AccessText } from './access-text'

/** Before people lock themselves out. Figma: 10:18027. */
export function LockOutWarning({
  address,
  onClose,
  onSave,
  text,
}: {
  address: string
  onClose: () => void
  onSave: () => void
  text: AccessText['lockOut']
}) {
  return (
    <Modal
      describedBy="lock-out"
      onClose={onClose}
      role="alertdialog"
      title={text.title}
    >
      <ModalBody>
        <Text
          color="$text"
          id="lock-out"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {text.text(address)}
        </Text>
      </ModalBody>
      <Actions onSave={onSave} text={text} />
    </Modal>
  )
}

function Actions({
  onSave,
  text,
}: {
  onSave: () => void
  text: AccessText['lockOut']
}) {
  const close = useCloseModal()
  return (
    <ModalActions>
      <Button onClick={close} variant="secondary">
        {text.cancel}
      </Button>
      <Button
        onClick={() => {
          close()
          onSave()
        }}
        variant="danger"
      >
        {text.save}
      </Button>
    </ModalActions>
  )
}
