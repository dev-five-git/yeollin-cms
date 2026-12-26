'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { NameList } from '@/components/common/NameList'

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

/** Figma: 222:37968, 260:83823. */
export function UnpublishDialog({
  name,
  onClose,
  onConfirm,
  words,
}: {
  /** What it is about, if more of it goes than what visitors see. */
  name?: string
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
      <ModalBody id="unpublish-description">
        {name && <NameList more={String} names={[name]} />}
        <Text color="$text" typography="body" wordBreak="keep-all">
          {words.unpublishNote}
          <br />
          {words.unpublishNote2}
        </Text>
      </ModalBody>
      <Actions onConfirm={onConfirm} words={words} />
    </Modal>
  )
}
