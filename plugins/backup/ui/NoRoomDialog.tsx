'use client'

import { Text, VStack } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { RoomNeeded } from './api'
import type { BackupText } from './backup-text'

/** Closes the dialog that it is in. */
export function CloseButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Why nothing can begin, and what would help. */
export function NoRoomNote({
  room,
  text: { room: words },
}: {
  room: RoomNeeded
  text: BackupText
}) {
  return (
    <VStack gap="16px" id="no-room">
      <Text color="$text" typography="body" wordBreak="keep-all">
        {words.amounts(room)}
      </Text>
      <Alert
        description={[
          words.enlargeFirst[room.disk],
          room.frees !== null && words.frees(room.frees),
        ]
          .filter(Boolean)
          .join(' ')}
        title={words.title[room.disk]}
        tone="error"
      />
    </VStack>
  )
}

/** A disk that is full would stop the site as well. Figma: 340:193785. */
export function NoRoomDialog({
  onClose,
  room,
  text,
  title,
}: {
  onClose: () => void
  room: RoomNeeded
  text: BackupText
  title: string
}) {
  return (
    <Modal
      describedBy="no-room"
      onClose={onClose}
      role="alertdialog"
      title={title}
    >
      <ModalBody>
        <NoRoomNote room={room} text={text} />
      </ModalBody>
      <ModalActions>
        <CloseButton>{text.close}</CloseButton>
      </ModalActions>
    </Modal>
  )
}
