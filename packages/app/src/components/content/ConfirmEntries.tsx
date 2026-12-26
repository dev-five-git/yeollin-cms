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
import { useRestoreNote } from '@/components/common/restore-note'
import { useLocale } from '@/lib/locale'

import type { ContentText } from './list-words'

function Actions({
  danger,
  label,
  onConfirm,
  text,
}: {
  danger: boolean
  label: string
  onConfirm: () => void
  text: ContentText
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button onClick={onConfirm} variant={danger ? 'danger' : 'primary'}>
        {label}
      </Button>
    </ModalActions>
  )
}

/** Names what is about to change. Figma: 228:56695 and 228:57042. */
export function ConfirmEntries({
  action,
  effect,
  entries,
  note,
  onClose,
  onConfirm,
  text,
}: {
  action: 'delete' | 'unpublish'
  /** What it changes on the site, where the status alone does not tell. */
  effect?: string
  /** Everything that is selected. */
  entries: { status: string; title: string }[]
  /** Said after everything else. */
  note?: string
  onClose: () => void
  onConfirm: () => void
  text: ContentText
}) {
  const { kept, warning } = useRestoreNote(useLocale())
  const removing = action === 'delete'
  const live = entries.filter(({ status }) => status === 'published')
  const named = removing ? entries : live
  const drafts = entries.length - live.length

  return (
    <Modal
      describedBy="confirm-entries"
      onClose={onClose}
      role="alertdialog"
      title={
        removing
          ? entries.length === 1
            ? text.deleteOne
            : text.deleteMany(entries.length)
          : text.unpublishTitle
      }
    >
      <ModalBody id="confirm-entries">
        <NameList
          more={text.more}
          names={named.map(({ title }) => title || text.untitled)}
        />
        <Text
          color="$text"
          typography="body"
          // An effect may have a line of its own.
          whiteSpace="pre-line"
          wordBreak="keep-all"
        >
          {removing
            ? warning +
              (kept ? '' : text.deleteAll) +
              (effect ??
                (live.length === 0
                  ? ''
                  : entries.length === 1
                    ? text.deleteLiveOne
                    : text.deleteLive(live.length)))
            : (effect ?? text.unpublishNote) +
              (drafts ? text.unpublishDrafts(drafts) : '')}
          {note}
        </Text>
      </ModalBody>
      <Actions
        danger={removing}
        label={removing ? text.delete : text.unpublishConfirm}
        onConfirm={onConfirm}
        text={text}
      />
    </Modal>
  )
}
