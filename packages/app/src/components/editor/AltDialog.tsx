'use client'

import { VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { mediaRulesQuery } from '@/lib/media'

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
  const required = useQuery(mediaRulesQuery).data?.altTextRequired ?? true
  const missing = !alt.trim()
  return (
    <Modal onClose={onClose} title={text.editAlt}>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          event.stopPropagation()
          if (!required || !missing) onSave(alt.trim())
        }}
      >
        <VStack gap="24px">
          <TextField
            help={text.altHelp}
            id="image-alt"
            label={text.alt}
            onChange={(event) => setAlt(event.target.value)}
            value={alt}
            warning={!required && missing ? text.altMissing.save : undefined}
          />
          <ModalActions>
            <CancelButton>{text.cancel}</CancelButton>
            <Button disabled={required && missing} type="submit">
              {text.save}
            </Button>
          </ModalActions>
        </VStack>
      </form>
    </Modal>
  )
}
