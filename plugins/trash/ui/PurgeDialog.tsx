'use client'

import { Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { NameList } from '@/components/common/NameList'

import type { TrashText } from './trash-text'

function Actions({
  onConfirm,
  text,
}: {
  onConfirm: () => void
  text: TrashText
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button onClick={onConfirm} variant="danger">
        {text.purge}
      </Button>
    </ModalActions>
  )
}

/** The last question before something is gone for good. Figma: 10:20203, 263:55940. */
export function PurgeDialog({
  losses,
  names,
  onClose,
  onConfirm,
  text,
}: {
  /** What else is gone with them. */
  losses: string[]
  names: string[]
  onClose: () => void
  onConfirm: () => void
  text: TrashText
}) {
  return (
    <Modal
      describedBy="purge"
      onClose={onClose}
      role="alertdialog"
      title={text.purgeTitle(names.length)}
    >
      <VStack gap="16px" id="purge">
        <NameList more={text.more} names={names} spaced />
        <Text color="$text" typography="body" wordBreak="keep-all">
          {losses.length > 0 && (
            <>
              {losses.join(' ')}
              <br />
            </>
          )}
          {text.purgeNote}
        </Text>
      </VStack>
      <Actions onConfirm={onConfirm} text={text} />
    </Modal>
  )
}
