'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { useVisit } from '@/lib/leave'
import type { Locale } from '@/lib/locale'

import type { BlockedItem } from './api'
import type { TrashText } from './trash-text'

function Close({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Something else has to come back first, if it can. Figma: 56:38855, 124:172950, 263:116521. */
export function BlockedDialog({
  item: { first, note, open, title },
  locale,
  onClose,
  onRestore,
  text,
}: {
  item: BlockedItem
  locale: Locale
  onClose: () => void
  /** Restores both. */
  onRestore: () => void
  text: TrashText
}) {
  const visit = useVisit()
  return (
    <Modal
      describedBy="blocked-note"
      onClose={onClose}
      role="alertdialog"
      title={title[locale]}
    >
      <ModalBody>
        <Text
          color="$text"
          id="blocked-note"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {note[locale]}
        </Text>
      </ModalBody>
      <ModalActions>
        <Close>{text.close}</Close>
        {first && <Button onClick={onRestore}>{first.label[locale]}</Button>}
        {open && (
          <Button onClick={() => visit(open.href)}>{open.label[locale]}</Button>
        )}
      </ModalActions>
    </Modal>
  )
}
