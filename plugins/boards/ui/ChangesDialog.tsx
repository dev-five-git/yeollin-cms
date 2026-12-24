'use client'

import { Text } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { Versions } from '@/components/content/Versions'
import { accountNameQuery, editTime } from '@/lib/content-edit'

import type { Change } from './post-changes'
import type { ReviewText } from './review-text'

function Close({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** What changes do to a post, next to what visitors see. Figma: 260:80546, 260:80633. */
export function ChangesDialog({
  changes,
  edit,
  note,
  onClose,
  planned,
  text,
  timeZone,
}: {
  changes: Change[]
  /** The last of the changes. */
  edit: { editedAt: string; editedBy: string }
  note: string
  onClose: () => void
  /** Visitors do not see the post yet. */
  planned: boolean
  text: ReviewText['compare']
  timeZone: string
}) {
  const person = useQuery(accountNameQuery(edit.editedBy)).data ?? ''
  const newer = [
    text.after,
    [person, editTime(edit.editedAt, timeZone)].join(' '),
  ]
  return (
    <Modal
      describedBy="changes-description"
      onClose={onClose}
      title={text.title}
      wide
    >
      <ModalBody>
        <Text
          color="$text"
          id="changes-description"
          typography="body"
          wordBreak="keep-all"
        >
          {note}
        </Text>
        {changes.length === 0 && (
          <Text color="$caption" typography="body">
            {text.same}
          </Text>
        )}
        {changes.map(({ after, before, image, label, note: about }) => (
          <Versions
            key={label}
            empty={text.empty}
            image={image}
            label={label}
            newer={{ label: newer.join(' · '), value: after }}
            note={about}
            older={{
              label: planned ? text.beforeApproved : text.before,
              value: before,
            }}
          />
        ))}
      </ModalBody>
      <ModalActions>
        <Close>{text.close}</Close>
      </ModalActions>
    </Modal>
  )
}
