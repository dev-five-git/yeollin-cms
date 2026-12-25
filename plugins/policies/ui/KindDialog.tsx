'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { isSlug } from '@/lib/content-draft'
import { nativeName } from '@/lib/content-edit'
import type { Names } from '@/lib/names'

import type { PolicyKind } from './api'
import type { PoliciesText } from './policies-text'

const MOST_LETTERS = 100
const SLUG = 'policy-slug'
const nameId = (code: string) => `policy-name-${code}`

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Names a kind of policy in every language. Figma: 23:54883 and 36:17599. */
export function KindDialog({
  kind,
  languages,
  onClose,
  onSave,
  taken,
  text,
}: {
  /** Left out for a new one. */
  kind?: PolicyKind
  /** The default one first. */
  languages: string[]
  onClose: () => void
  /** Answers whether the slug is free. */
  onSave: (names: Names, slug: string) => Promise<boolean>
  /** Slugs of the others. */
  taken: string[]
  text: PoliciesText
}) {
  const words = text.kind
  const [names, setNames] = useState<Names>(kind?.names ?? {})
  const [slug, setSlug] = useState(kind?.slug ?? '')
  const [errors, setErrors] = useState<{ name?: string; slug?: string }>({})
  const [busy, setBusy] = useState(false)
  const [owner] = languages
  const locked = Boolean(kind?.started)

  const refuse = (found: typeof errors) => {
    setErrors(found)
    document.getElementById(found.name ? nameId(owner) : SLUG)?.focus()
  }
  const save = async () => {
    if (busy) return
    const wanted = slug.trim()
    const wrong = !wanted
      ? words.slugMissing
      : !isSlug(wanted)
        ? words.slugFormat
        : taken.includes(wanted)
          ? words.slugTaken
          : undefined
    const found = {
      ...(!names[owner]?.trim() && { name: words.missing }),
      ...(!locked && wrong && { slug: wrong }),
    }
    if (Object.keys(found).length > 0) return refuse(found)
    setBusy(true)
    const free = await onSave(names, wanted)
    setBusy(false)
    if (!free) refuse({ slug: words.slugTaken })
  }

  return (
    <Modal onClose={onClose} title={kind ? words.rename : text.add}>
      <Box
        as="form"
        id="policy-form"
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
              error={code === owner ? errors.name : undefined}
              help={
                code === owner ? undefined : words.fallback(nativeName(owner))
              }
              id={nameId(code)}
              label={
                languages.length > 1
                  ? words.nameIn(nativeName(code))
                  : words.name
              }
              maxLength={MOST_LETTERS}
              onChange={({ currentTarget }) => {
                const { value } = currentTarget
                if (code === owner) setErrors({ ...errors, name: undefined })
                setNames({ ...names, [code]: value })
              }}
              placeholder={code.startsWith('en') ? words.example : undefined}
              value={names[code] ?? ''}
            />
          ))}
          <TextField
            autoComplete="off"
            disabled={locked}
            error={errors.slug}
            help={locked ? words.slugLocked : words.slugHelp}
            id={SLUG}
            label={words.slug}
            maxLength={MOST_LETTERS}
            onChange={({ currentTarget }) => {
              setErrors({ ...errors, slug: undefined })
              setSlug(currentTarget.value)
            }}
            value={slug}
          />
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {kind ? words.renameNote : words.firstNote}
          </Text>
        </VStack>
      </Box>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button
          aria-busy={busy}
          disabled={busy}
          form="policy-form"
          type="submit"
        >
          {kind ? text.save : words.confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}
