'use client'

import { Text, VStack } from '@devup-ui/react'
import { type FormEvent, useId, useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { ContentRequestError } from '@/lib/content'
import { isSlug } from '@/lib/content-draft'
import { showToast } from '@/lib/toast'

import { type Position, request } from './api'
import type { BannersText } from './banners-text'

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Adds a position, or gives one another name. Figma: 263:85264. */
export function PositionDialog({
  onClose,
  onSaved,
  position,
  text,
}: {
  onClose: () => void
  onSaved: () => Promise<unknown>
  /** Nothing for a new one. */
  position?: Position
  text: BannersText
}) {
  const words = text.positions
  const form = useId()
  const [name, setName] = useState(position?.name ?? '')
  const [slug, setSlug] = useState('')
  const [errors, setErrors] = useState<{ name?: string; slug?: string }>({})
  const [busy, setBusy] = useState(false)

  const refuse = (found: { name?: string; slug?: string }) => {
    setErrors(found)
    document
      .getElementById(found.name ? 'position-name' : 'position-slug')
      ?.focus()
  }
  const save = async (event: FormEvent) => {
    event.preventDefault()
    if (busy) return
    const found = {
      ...(!name.trim() && { name: words.nameError }),
      ...(!position && !isSlug(slug) && { slug: words.slugError }),
    }
    if (Object.keys(found).length > 0) return refuse(found)
    setBusy(true)
    try {
      await (position
        ? request(`/positions/${position.id}`, 'PATCH', { name })
        : request('/positions', 'POST', { name, slug }))
      await onSaved()
      showToast(position ? words.renamed : words.added)
      onClose()
    } catch (cause) {
      setBusy(false)
      if (
        cause instanceof ContentRequestError &&
        cause.body.code === 'DUPLICATE_SLUG'
      ) {
        return refuse({ slug: words.slugTaken })
      }
      showToast(text.saveFailed, 'error')
    }
  }

  return (
    <Modal onClose={onClose} title={position ? words.rename : words.add}>
      <VStack as="form" gap="20px" id={form} noValidate onSubmit={save}>
        <TextField
          error={errors.name}
          id="position-name"
          label={words.name}
          maxLength={100}
          onChange={(event) => {
            setName(event.target.value)
            setErrors(({ slug: kept }) => ({ slug: kept }))
          }}
          placeholder={words.namePlaceholder}
          value={name}
        />
        {!position && (
          <TextField
            autoCapitalize="none"
            autoComplete="off"
            error={errors.slug}
            help={words.slugHelp}
            id="position-slug"
            label={words.slug}
            maxLength={100}
            onChange={(event) => {
              setSlug(event.target.value)
              setErrors(({ name: kept }) => ({ name: kept }))
            }}
            placeholder={words.slugPlaceholder}
            spellCheck={false}
            value={slug}
          />
        )}
      </VStack>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button aria-busy={busy} disabled={busy} form={form} type="submit">
          {position ? text.save : words.confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}

/** Why a position has to stay. Figma: 263:85496. */
export function KeptPosition({
  onClose,
  onShow,
  position,
  text,
}: {
  onClose: () => void
  /** Opens its banners. */
  onShow: () => void
  position: Position
  text: BannersText
}) {
  const words = text.positions
  const { banners, inTrash, name } = position
  const used = banners + inTrash
  return (
    <Modal
      describedBy="kept-position"
      onClose={onClose}
      role="alertdialog"
      title={words.inUseTitle}
    >
      <VStack gap="16px" id="kept-position">
        <Text color="$text" typography="body" wordBreak="keep-all">
          {used > 0 ? words.inUse(name, used) : words.last}
        </Text>
        {inTrash > 0 && (
          <Text color="$caption" typography="caption">
            {words.inUseTrash(inTrash)}
          </Text>
        )}
      </VStack>
      <ModalActions>
        <Cancel>{text.close}</Cancel>
        {banners > 0 && <Button onClick={onShow}>{words.showBanners}</Button>}
      </ModalActions>
    </Modal>
  )
}
