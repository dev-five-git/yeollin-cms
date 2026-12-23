'use client'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions } from '@/components/common/Modal'
import { type ContentConflict, languageName } from '@/lib/content-edit'

import { useEditText, who } from './edit-text'
import { EditDescription } from './EditDescription'

/** Names everyone once, although one person may have changed both parts. */
const everyone = (conflicts: ContentConflict[]) =>
  [...new Set(conflicts.map(who))].join(', ')

/** Saving would undo an edit nobody here has seen. Figma: ST-10 (225:55473). */
export function ConflictNotice({
  conflicts,
  language,
  onClose,
  onSave,
  onShow,
}: {
  conflicts: ContentConflict[]
  /** Code of the language that was being saved. */
  language: string
  onClose: () => void
  onSave: () => void
  onShow: () => void
}) {
  const { locale, text, time } = useEditText()
  return (
    <Modal
      describedBy="conflict-description"
      onClose={onClose}
      role="alertdialog"
      title={text.title}
    >
      <EditDescription id="conflict-description">
        {[
          ...conflicts.map((conflict) =>
            text.changed(
              who(conflict),
              time(conflict.edit.editedAt ?? ''),
              conflict.part === 'content'
                ? text.content(languageName(language, locale))
                : text.shared,
            ),
          ),
          text.kept(everyone(conflicts)),
        ].join(' ')}
      </EditDescription>
      <ModalActions>
        <Button onClick={onSave} variant="secondary">
          {text.save}
        </Button>
        <Button onClick={onShow}>{text.show}</Button>
      </ModalActions>
    </Modal>
  )
}
