'use client'

import { Text, VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { isSlug } from '@/lib/content-draft'

import { type TakenSlug } from './api'
import type { TrashText } from './trash-text'

const SLUG = 'restored-slug'

function Fields({
  note,
  onRestore,
  taken,
  text,
}: {
  note: string
  onRestore: (slug: string) => Promise<'done' | 'failed' | 'taken'>
  taken: TakenSlug
  text: TrashText
}) {
  const close = useCloseModal()
  const [slug, setSlug] = useState(taken.suggestion)
  const [error, setError] = useState<string>()
  const [busy, setBusy] = useState(false)

  const refuse = (reason: string) => {
    setError(reason)
    document.getElementById(SLUG)?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (busy) return
    const wanted = slug.trim()
    if (!isSlug(wanted)) return refuse(text.slugError)
    setBusy(true)
    const outcome = await onRestore(wanted)
    setBusy(false)
    if (outcome === 'done') close()
    if (outcome === 'taken') refuse(text.slugTaken)
  }

  return (
    <VStack
      as="form"
      gap="24px"
      noValidate
      onSubmit={(event: FormEvent) => void submit(event)}
    >
      <VStack gap="16px">
        <Text
          color="$text"
          id="restore-description"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {note}
        </Text>
        <TextField
          autoCapitalize="none"
          autoComplete="off"
          error={error}
          help={text.slugHelp}
          id={SLUG}
          label={text.slug}
          maxLength={100}
          onChange={({ currentTarget }) => {
            setSlug(currentTarget.value)
            setError(undefined)
          }}
          spellCheck={false}
          value={slug}
        />
      </VStack>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={busy} disabled={busy} type="submit">
          {text.slugConfirm}
        </Button>
      </ModalActions>
    </VStack>
  )
}

/** Asks for another slug, as someone else uses the old one. Figma: 56:38434. */
export function RestoreDialog({
  note,
  onClose,
  onRestore,
  taken,
  text,
}: {
  /** What uses the slug, and how this one comes back. */
  note: string
  onClose: () => void
  onRestore: (slug: string) => Promise<'done' | 'failed' | 'taken'>
  taken: TakenSlug
  text: TrashText
}) {
  return (
    <Modal
      describedBy="restore-description"
      onClose={onClose}
      title={text.slugTitle}
    >
      <Fields note={note} onRestore={onRestore} taken={taken} text={text} />
    </Modal>
  )
}
