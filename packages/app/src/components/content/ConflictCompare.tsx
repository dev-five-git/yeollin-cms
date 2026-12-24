'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import { type EditWords, type SeenEdit, useEditText } from './edit-text'
import { EditDescription } from './EditDescription'
import { Versions } from './Versions'

export interface Difference {
  /** The values are references to images. */
  image?: boolean
  label: string
  latest: string
  mine: string
  /** The edit that `latest` comes from. */
  part: string
}

function BackButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Both versions next to each other, only to copy from. Figma: 225:55736, 225:55897. */
export function ConflictCompare({
  differences,
  edits,
  onClose,
  onSave,
  text,
}: {
  differences: Difference[]
  edits: SeenEdit[]
  onClose: () => void
  onSave: () => void
  text: EditWords
}) {
  const { time } = useEditText()
  return (
    <Modal
      describedBy="compare-description"
      onClose={onClose}
      title={text.compareTitle}
      wide
    >
      <ModalBody>
        <EditDescription id="compare-description">
          {[
            // The time and name of each one are next to its fields.
            ...(edits.length > 1
              ? [text.compareAll]
              : edits.map(({ at, by, saved }) =>
                  text.compare(by, time(at), saved),
                )),
            text.copy,
          ].join(' ')}
        </EditDescription>
        {differences.length === 0 && (
          <Text color="$caption" typography="body">
            {text.same}
          </Text>
        )}
        {differences.map(({ image, label, latest, mine, part }, index) => {
          const edit = edits.find((seen) => seen.part === part)
          return (
            // Two of them may have the same name.
            <Versions
              key={index}
              empty={text.empty}
              image={image}
              label={label}
              newer={{
                label: edit
                  ? `${text.latest} · ${edit.by} ${time(edit.at)}`
                  : text.latest,
                value: latest,
              }}
              older={{ label: text.mine, value: mine }}
            />
          )
        })}
      </ModalBody>
      <ModalActions>
        <BackButton>{text.back}</BackButton>
        <Button onClick={onSave}>{text.save}</Button>
      </ModalActions>
    </Modal>
  )
}
