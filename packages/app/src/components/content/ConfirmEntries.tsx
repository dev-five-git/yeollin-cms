'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import type { ContentEntry } from '@/lib/content'

import type { ContentText } from './list-words'

const NAMED = 3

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
  entries,
  onClose,
  onConfirm,
  text,
}: {
  action: 'delete' | 'unpublish'
  /** Everything that is selected. */
  entries: ContentEntry[]
  onClose: () => void
  onConfirm: () => void
  text: ContentText
}) {
  const removing = action === 'delete'
  const live = entries.filter(({ status }) => status === 'published')
  const named = removing ? entries : live
  const drafts = entries.length - live.length
  const rest = named.length - NAMED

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
      <VStack gap="16px" id="confirm-entries">
        <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
          {named.slice(0, NAMED).map(({ id, title }) => (
            <Text
              key={id}
              color="$title"
              overflowWrap="anywhere"
              typography="body600"
            >
              {title || text.untitled}
            </Text>
          ))}
          {rest > 0 && (
            <Text color="$title" typography="body600">
              {text.more(rest)}
            </Text>
          )}
        </VStack>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {removing
            ? text.deleteNote +
              (live.length === 0
                ? ''
                : entries.length === 1
                  ? text.deleteLiveOne
                  : text.deleteLive(live.length))
            : text.unpublishNote + (drafts ? text.unpublishDrafts(drafts) : '')}
        </Text>
      </VStack>
      <Actions
        danger={removing}
        label={removing ? text.delete : text.unpublishConfirm}
        onConfirm={onConfirm}
        text={text}
      />
    </Modal>
  )
}
