'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'

import type { EditorWords } from './editor-words'

function Actions({
  onSave,
  words,
}: {
  onSave: () => void
  words: EditorWords
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {words.cancel}
      </Button>
      <Button onClick={onSave}>{words.save}</Button>
    </ModalActions>
  )
}

/** Before a published entry gets another address. Figma: 56:34910. */
export function SlugDialog({
  from,
  onClose,
  onSave,
  to,
  words,
}: {
  from: string
  onClose: () => void
  onSave: (remember: boolean) => void
  to: string
  words: EditorWords
}) {
  const [remember, setRemember] = useState(true)
  return (
    <Modal
      describedBy="slug-description"
      onClose={onClose}
      role="alertdialog"
      title={words.slugChanged}
    >
      <ModalBody id="slug-description">
        <Text color="$text" typography="body" wordBreak="keep-all">
          {words.slugChangedNote}
        </Text>
        <VStack>
          {[
            [words.slugOld, from],
            [words.slugNew, to],
          ].map(([label, slug], index) => (
            <Flex
              key={label}
              borderTop={index ? 'solid 1px $borderLight' : 'none'}
              gap="16px"
              py="10px"
            >
              <Text color="$caption" flexShrink={0} typography="body" w="80px">
                {label}
              </Text>
              <Text color="$text" overflowWrap="anywhere" typography="body">
                /{slug}
              </Text>
            </Flex>
          ))}
        </VStack>
        <VStack gap="8px">
          <Flex>
            <LabeledCheckbox checked={remember} onChange={setRemember}>
              {words.slugRemember}
            </LabeledCheckbox>
          </Flex>
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {words.slugRememberHelp}
          </Text>
        </VStack>
      </ModalBody>
      <Actions onSave={() => onSave(remember)} words={words} />
    </Modal>
  )
}
