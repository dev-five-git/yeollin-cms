'use client'

import { Box, Flex } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { isLinkAddress } from '@/lib/rich-text-paste'

import type { EditorText } from './editor-text'

export interface LinkValue {
  address: string
  newWindow: boolean
  text: string
}

function Actions({
  editing,
  onRemove,
  text,
}: {
  editing: boolean
  onRemove: () => void
  text: EditorText
}) {
  return (
    <ModalActions>
      {editing && (
        <>
          <Button onClick={onRemove} variant="dangerSecondary">
            {text.removeLink}
          </Button>
          <Box display={['none', 'block']} flex="1" />
        </>
      )}
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button type="submit">{editing ? text.save : text.insert}</Button>
    </ModalActions>
  )
}

/** Figma: 230:54177 and 230:54224. */
export function LinkDialog({
  editing,
  initial,
  onClose,
  onRemove,
  onSave,
  text,
}: {
  /** The cursor is in a link. */
  editing: boolean
  initial: LinkValue
  onClose: () => void
  onRemove: () => void
  onSave: (value: LinkValue) => void
  text: EditorText
}) {
  const [value, setValue] = useState(initial)
  const [tried, setTried] = useState(false)
  const address = value.address.trim()
  const errors = {
    address: isLinkAddress(address) ? undefined : text.addressError,
    text: value.text.trim() ? undefined : text.textError,
  }

  return (
    <Modal onClose={onClose} title={editing ? text.editLink : text.insertLink}>
      <ModalForm
        changed={JSON.stringify(value) !== JSON.stringify(initial)}
        leaveText={text.discard}
        onSubmit={(event) => {
          event.preventDefault()
          // The editor may be inside the form of a page.
          event.stopPropagation()
          setTried(true)
          if (!errors.address && !errors.text) onSave({ ...value, address })
        }}
        pageAsks
      >
        <ModalBody>
          <TextField
            error={tried ? errors.text : undefined}
            id="link-text"
            label={text.text}
            onChange={(event) =>
              setValue({ ...value, text: event.target.value })
            }
            value={value.text}
          />
          <TextField
            error={tried ? errors.address : undefined}
            id="link-address"
            inputMode="url"
            label={text.address}
            onChange={(event) =>
              setValue({ ...value, address: event.target.value })
            }
            value={value.address}
          />
          <Flex>
            <LabeledCheckbox
              checked={value.newWindow}
              onChange={(newWindow) => setValue({ ...value, newWindow })}
            >
              {text.newWindow}
            </LabeledCheckbox>
          </Flex>
        </ModalBody>
        <Actions editing={editing} onRemove={onRemove} text={text} />
      </ModalForm>
    </Modal>
  )
}
