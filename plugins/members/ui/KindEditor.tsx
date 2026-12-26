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

import type { KindDraft } from './kinds-draft'
import type { SettingsText } from './settings-text'

const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/
const [NAME_ID, SLUG_ID] = ['kind-name', 'kind-slug']
const MOST_LETTERS = 50

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Names a kind of members. Figma: 292:146107 and 292:173213. */
export function KindEditor({
  kind,
  onClose,
  onSave,
  others,
  text,
}: {
  /** Left out for a new one. */
  kind?: KindDraft
  onClose: () => void
  onSave: (name: string, slug: string) => void
  others: KindDraft[]
  text: SettingsText
}) {
  const words = text.addKind
  const [name, setName] = useState(kind?.name ?? '')
  const [slug, setSlug] = useState(kind?.slug ?? '')
  const [errors, setErrors] = useState<{ name?: string; slug?: string }>({})
  /** Sites know it already. */
  const locked = Boolean(kind && !kind.isNew)

  const save = () => {
    const [newName, newSlug] = [name.trim().replace(/\s+/g, ' '), slug.trim()]
    const found = {
      name: !newName
        ? words.nameMissing
        : others.some((one) => one.name.toLowerCase() === newName.toLowerCase())
          ? words.nameTaken
          : undefined,
      slug: locked
        ? undefined
        : !newSlug
          ? words.slugMissing
          : !SLUG.test(newSlug)
            ? words.slugFormat
            : others.some((one) => one.slug === newSlug)
              ? words.slugTaken
              : undefined,
    }
    setErrors(found)
    if (found.name || found.slug) {
      document.getElementById(found.name ? NAME_ID : SLUG_ID)?.focus()
      return
    }
    onSave(newName, newSlug)
  }

  return (
    <Modal onClose={onClose} title={kind ? words.edit : words.title}>
      <ModalBody>
        <Box
          as="form"
          id="kind-form"
          noValidate
          onSubmit={(event) => {
            event.preventDefault()
            save()
          }}
        >
          <VStack gap="16px">
            <TextField
              autoComplete="off"
              error={errors.name}
              help={words.nameHelp}
              id={NAME_ID}
              label={words.name}
              maxLength={MOST_LETTERS}
              onChange={({ currentTarget }) => {
                setErrors({ ...errors, name: undefined })
                setName(currentTarget.value)
              }}
              placeholder={words.nameExample}
              value={name}
            />
            <TextField
              autoCapitalize="none"
              autoComplete="off"
              disabled={locked}
              error={errors.slug}
              help={locked ? words.slugLocked : words.slugHelp}
              id={SLUG_ID}
              label={words.slug}
              maxLength={MOST_LETTERS}
              onChange={({ currentTarget }) => {
                setErrors({ ...errors, slug: undefined })
                setSlug(currentTarget.value)
              }}
              placeholder={words.slugExample}
              value={slug}
            />
          </VStack>
        </Box>
      </ModalBody>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button form="kind-form" type="submit">
          {kind ? words.save : words.confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}
