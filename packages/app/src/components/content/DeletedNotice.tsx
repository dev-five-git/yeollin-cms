'use client'

import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { LeaveDialog } from '@/components/common/LeaveDialog'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { useRestoreNote } from '@/components/common/restore-note'
import type { ContentDeletion } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'

import { type EditWords, useEditText } from './edit-text'
import { EditDescription } from './EditDescription'

function DeletedActions({
  onLeave,
  text,
}: {
  onLeave: () => void
  text: EditWords
}) {
  return (
    <ModalActions>
      <Button onClick={onLeave} variant="secondary">
        {text.list}
      </Button>
      <Button onClick={useCloseModal()}>{text.back}</Button>
    </ModalActions>
  )
}

/** The entry is gone, the text on the screen is not. Figma: 225:56084. */
export function DeletedNotice({
  deletion,
  onClose,
  onLeave,
  text,
}: {
  deletion: ContentDeletion
  onClose: () => void
  onLeave: () => void
  text: EditWords
}) {
  const { time } = useEditText()
  const { edited } = useRestoreNote(useLocale())
  const [leaving, setLeaving] = useState(false)
  if (leaving) return <LeaveDialog onLeave={onLeave} onStay={onClose} />
  return (
    <Modal
      describedBy="deleted-description"
      onClose={onClose}
      role="alertdialog"
      title={text.deletedTitle}
    >
      <ModalBody>
        <EditDescription id="deleted-description">
          {text.deleted(
            deletion.deletedBy,
            time(deletion.deletedAt),
            deletion.restorable ? `${edited} ` : '',
          )}
        </EditDescription>
      </ModalBody>
      <DeletedActions onLeave={() => setLeaving(true)} text={text} />
    </Modal>
  )
}
