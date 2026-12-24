'use client'

import { Box, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { nativeName } from '@/lib/content-edit'

import type { Names } from './api'
import type { BoardsText } from './boards-text'

const MOST_LETTERS = 100

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** A new category, or other names for one. Figma: 260:71843 and 260:71977. */
export function CategoryDialog({
  languages,
  names,
  onClose,
  onSave,
  taken,
  text,
}: {
  /** The default one first. */
  languages: string[]
  /** Left out for a new one. */
  names?: Names
  onClose: () => void
  onSave: (names: Names) => void
  /** Names of the others in the default language. */
  taken: string[]
  text: BoardsText
}) {
  const [draft, setDraft] = useState<Names>(names ?? {})
  const [error, setError] = useState('')
  const [owner, ...others] = languages

  const save = () => {
    const name = draft[owner]?.trim() ?? ''
    const wrong = !name
      ? text.categories.missing
      : taken.some((other) => other.toLowerCase() === name.toLowerCase())
        ? text.categories.taken
        : ''
    if (!wrong) return onSave(draft)
    setError(wrong)
    document.getElementById(`category-${owner}`)?.focus()
  }

  return (
    <Modal
      onClose={onClose}
      title={names ? text.categories.change : text.categories.add}
    >
      <Box
        as="form"
        id="category-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault()
          save()
        }}
      >
        <VStack gap="20px">
          <TextField
            autoComplete="off"
            error={error || undefined}
            id={`category-${owner}`}
            label={others.length > 0 ? nativeName(owner) : text.categories.name}
            maxLength={MOST_LETTERS}
            onChange={(event) => {
              setError('')
              setDraft({ ...draft, [owner]: event.target.value })
            }}
            value={draft[owner] ?? ''}
          />
          {others.map((code) => (
            <TextField
              key={code}
              autoComplete="off"
              help={text.categories.fallback(nativeName(owner))}
              id={`category-${code}`}
              label={nativeName(code)}
              maxLength={MOST_LETTERS}
              onChange={(event) =>
                setDraft({ ...draft, [code]: event.target.value })
              }
              placeholder={
                code.startsWith('en') ? text.categories.placeholder : undefined
              }
              value={draft[code] ?? ''}
            />
          ))}
        </VStack>
      </Box>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button form="category-form" type="submit">
          {names ? text.change : text.add}
        </Button>
      </ModalActions>
    </Modal>
  )
}
