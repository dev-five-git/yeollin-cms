'use client'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, ModalBody } from '@/components/common/Modal'

import { type EditWords, type SeenEdit, useEditText } from './edit-text'
import { EditDescription } from './EditDescription'

/** Names everyone once, although one person may have changed both parts. */
const everyone = (edits: SeenEdit[]) =>
  [...new Set(edits.map(({ by }) => by))].join(', ')

/** Saving would undo an edit nobody here has seen. Figma: ST-10 (225:55473). */
export function ConflictNotice({
  edits,
  onClose,
  onSave,
  onShow,
  text,
}: {
  edits: SeenEdit[]
  onClose: () => void
  onSave: () => void
  onShow: () => void
  text: EditWords
}) {
  const { time } = useEditText()
  return (
    <Modal
      describedBy="conflict-description"
      onClose={onClose}
      role="alertdialog"
      title={text.title}
    >
      <ModalBody>
        <EditDescription id="conflict-description">
          {[
            ...edits.map(({ at, by, changed }) =>
              text.changed(by, time(at), changed),
            ),
            text.kept(everyone(edits)),
          ].join(' ')}
        </EditDescription>
      </ModalBody>
      <ModalActions>
        <Button onClick={onSave} variant="secondary">
          {text.save}
        </Button>
        <Button onClick={onShow}>{text.show}</Button>
      </ModalActions>
    </Modal>
  )
}
