'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions } from '@/components/common/Modal'

import type { FormText } from './form-text'

/** Before a form asks for personal data without consent. Figma: 237:57710. */
export function ConsentWarning({
  names,
  onAdd,
  onClose,
  onSave,
  text,
}: {
  /** Fields that ask for the data. */
  names: string[]
  onAdd: () => void
  onClose: () => void
  onSave: () => void
  text: FormText['consent']
}) {
  return (
    <Modal
      describedBy="without-consent"
      onClose={onClose}
      role="alertdialog"
      title={text.title}
    >
      <VStack gap="16px" id="without-consent">
        <Text
          color="$text"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {text.body(names)}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {text.note}
        </Text>
      </VStack>
      <ModalActions>
        <Button onClick={onSave} variant="secondary">
          {text.save}
        </Button>
        <Button onClick={onAdd}>{text.add}</Button>
      </ModalActions>
    </Modal>
  )
}
