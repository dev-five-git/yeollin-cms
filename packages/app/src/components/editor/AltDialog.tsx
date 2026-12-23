'use client'

import { VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'

import type { EditorText } from './editor-text'

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Changes the description of an image in the text. */
export function AltDialog({
  initial,
  onClose,
  onSave,
  text,
}: {
  initial: string
  onClose: () => void
  onSave: (alt: string) => void
  text: EditorText
}) {
  const [alt, setAlt] = useState(initial)
  return (
    <Modal onClose={onClose} title={text.editAlt}>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          event.stopPropagation()
          if (alt.trim()) onSave(alt.trim())
        }}
      >
        <VStack gap="24px">
          <TextField
            help={text.altHelp}
            id="image-alt"
            label={text.alt}
            onChange={(event) => setAlt(event.target.value)}
            value={alt}
          />
          <ModalActions>
            <CancelButton>{text.cancel}</CancelButton>
            <Button disabled={!alt.trim()} type="submit">
              {text.save}
            </Button>
          </ModalActions>
        </VStack>
      </form>
    </Modal>
  )
}
