'use client'

import { Box, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { nativeName } from '@/lib/content-edit'
import type { Names } from '@/lib/names'

const MOST_LETTERS = 100

export interface NamesText {
  cancel: string
  confirm: string
  /** What visitors get without a name in their language. */
  fallback: (language: string) => string
  missing: string
  /** The label on sites with one language. */
  name: string
  /** By language. */
  placeholders: Record<string, string>
  taken: string
  title: string
}

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Names in every language of the site. Figma: 260:71843, 260:71977, and 263:106854. */
export function NamesDialog({
  languages,
  names,
  onClose,
  onSave,
  taken,
  text,
}: {
  /** The default one first. */
  languages: string[]
  /** Left out for something new. */
  names?: Names
  onClose: () => void
  /** Answers what is wrong with the name in the default language, if something is. */
  onSave: (names: Names) => Promise<string | undefined> | undefined
  /** Names of the others in the default language, unless the server compares them. */
  taken?: string[]
  text: NamesText
}) {
  const [draft, setDraft] = useState<Names>(names ?? {})
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [owner, ...others] = languages

  const save = async () => {
    if (busy) return
    const name = draft[owner]?.trim() ?? ''
    let wrong: string | undefined
    if (!name) wrong = text.missing
    else if (taken?.some((one) => one.toLowerCase() === name.toLowerCase())) {
      wrong = text.taken
    } else {
      setBusy(true)
      wrong = await onSave(draft)
      setBusy(false)
    }
    if (!wrong) return
    setError(wrong)
    document.getElementById(`category-${owner}`)?.focus()
  }

  return (
    <Modal onClose={onClose} title={text.title}>
      <ModalBody>
        <Box
          as="form"
          id="category-form"
          noValidate
          onSubmit={(event) => {
            event.preventDefault()
            void save()
          }}
        >
          <VStack gap="20px">
            {languages.map((code) => (
              <TextField
                key={code}
                autoComplete="off"
                error={(code === owner && error) || undefined}
                help={
                  code === owner ? undefined : text.fallback(nativeName(owner))
                }
                id={`category-${code}`}
                label={others.length > 0 ? nativeName(code) : text.name}
                maxLength={MOST_LETTERS}
                onChange={(event) => {
                  if (code === owner) setError('')
                  setDraft({ ...draft, [code]: event.target.value })
                }}
                placeholder={text.placeholders[code.split('-')[0]]}
                value={draft[code] ?? ''}
              />
            ))}
          </VStack>
        </Box>
      </ModalBody>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button
          aria-busy={busy}
          disabled={busy}
          form="category-form"
          type="submit"
        >
          {text.confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}
