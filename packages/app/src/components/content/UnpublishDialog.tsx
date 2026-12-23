'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'

import type { EditorWords } from './editor-words'

function Actions({
  onConfirm,
  words,
}: {
  onConfirm: () => void
  words: EditorWords
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {words.cancel}
      </Button>
      <Button onClick={onConfirm}>{words.unpublish}</Button>
    </ModalActions>
  )
}

/** Figma: 222:37968. */
export function UnpublishDialog({
  onClose,
  onConfirm,
  words,
}: {
  onClose: () => void
  onConfirm: () => void
  words: EditorWords
}) {
  return (
    <Modal
      describedBy="unpublish-description"
      onClose={onClose}
      role="alertdialog"
      title={words.unpublishTitle}
    >
      <Text
        color="$text"
        id="unpublish-description"
        typography="body"
        wordBreak="keep-all"
      >
        {words.unpublishNote}
        <br />
        {words.unpublishNote2}
      </Text>
      <Actions onConfirm={onConfirm} words={words} />
    </Modal>
  )
}
