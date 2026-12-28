'use client'

import { Text } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { useKeepsDeleted } from '@/components/layout/build-context'
import { ContentRequestError } from '@/lib/content'
import { isSlug } from '@/lib/content-draft'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { showToast } from '@/lib/toast'

import { type Position, positionsQuery, request } from './api'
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
  const [name, setName] = useState(position?.name ?? '')
  const [slug, setSlug] = useState('')
  const [errors, setErrors] = useState<{ name?: string; slug?: string }>({})
  const [busy, setBusy] = useState(false)
  const once = useMakeOnce<Pick<Position, 'name' | 'slug'>>(
    positionsQuery.queryKey,
  )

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
        : once.make(
            { name, slug },
            {
              changed: changedFields,
              create: (wanted, number) =>
                request<Position>('/positions', 'POST', wanted, number),
              fixed: 'slug',
              goOn: (id) =>
                request<Position>(`/positions/${id}`, 'PATCH', { name }),
            },
          ))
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
      <ModalForm
        changed={name !== (position?.name ?? '') || slug !== ''}
        onSubmit={(event) => void save(event)}
      >
        <ModalBody gap="20px">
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
        </ModalBody>
        <ModalActions>
          <Cancel>{text.cancel}</Cancel>
          <Button aria-busy={busy} disabled={busy} type="submit">
            {position ? text.save : words.confirm}
          </Button>
        </ModalActions>
      </ModalForm>
    </Modal>
  )
}

/** Why a position has to stay. Figma: 263:85496, 263:94142. */
export function KeptPosition({
  onClose,
  onShow,
  onShowTrash,
  only,
  position,
  text,
}: {
  onClose: () => void
  /** Opens its banners. */
  onShow: () => void
  onShowTrash: () => void
  /** Whether there is no other position, so that its banners could not move either. */
  only: boolean
  position: Position
  text: BannersText
}) {
  const words = text.positions
  const { banners, inTrash, name } = position
  // Deleting a banner is not enough while the trash still keeps it.
  const kept = useKeepsDeleted()
  return (
    <Modal
      describedBy="kept-position"
      onClose={onClose}
      role="alertdialog"
      title={words.inUseTitle}
    >
      <ModalBody id="kept-position">
        <Text color="$text" typography="body" wordBreak="keep-all">
          {only
            ? words.last
            : banners > 0
              ? words.inUse(name, banners, inTrash, kept)
              : words.onlyInTrash(name, inTrash)}
        </Text>
        {!only && banners > 0 && kept && (
          <Text color="$caption" typography="caption">
            {words.inUseTrash(inTrash)}
          </Text>
        )}
      </ModalBody>
      <ModalActions>
        <Cancel>{text.close}</Cancel>
        {!only &&
          (banners > 0 ? (
            <Button onClick={onShow}>{words.showBanners}</Button>
          ) : (
            kept && <Button onClick={onShowTrash}>{words.showTrash}</Button>
          ))}
      </ModalActions>
    </Modal>
  )
}
