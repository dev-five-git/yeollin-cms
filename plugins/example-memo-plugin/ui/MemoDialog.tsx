'use client'

import { Text } from '@devup-ui/react'
import { useQueryClient } from '@tanstack/react-query'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { TextArea } from '@/components/common/TextArea'
import { TextField } from '@/components/common/TextField'
import { ContentRequestError } from '@/lib/content'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { showToast } from '@/lib/toast'

import {
  changeMemo,
  createMemo,
  type Memo,
  type MemoDraft,
  memosQuery,
} from './api'
import type { MemosText } from './memos-text'

interface Props {
  isNew: boolean
  /** Left out for a new one, and for one that is gone. */
  memo?: Memo
  text: MemosText
}

/** Writes a memo. There are only two fields, so it needs no page of its own. */
export function MemoDialog({
  onClose,
  ...form
}: Props & { onClose: () => void }) {
  const { isNew, memo, text } = form
  return (
    <Modal onClose={onClose} title={isNew ? text.add : text.edit}>
      {isNew || memo ? (
        <MemoForm {...form} />
      ) : (
        <ModalBody>
          <Text color="$text" typography="body">
            {text.gone}
          </Text>
        </ModalBody>
      )}
    </Modal>
  )
}

function MemoForm({ memo, text }: Props) {
  // Closes with its animation, as the X does.
  const close = useCloseModal()
  const client = useQueryClient()
  const once = useMakeOnce<MemoDraft>(memosQuery.queryKey)
  const [begun] = useState<MemoDraft>({
    content: memo?.content ?? '',
    title: memo?.title ?? '',
  })
  const [draft, setDraft] = useState(begun)
  const [errors, setErrors] = useState<Partial<MemoDraft>>({})
  const [saving, setSaving] = useState(false)

  const write = (field: keyof MemoDraft, value: string) => {
    setDraft({ ...draft, [field]: value })
    setErrors({ ...errors, [field]: undefined })
  }

  /** Shows what is wrong in every field, and whether something is. */
  const refuse = () => {
    const wrong: Partial<MemoDraft> = {
      ...(!draft.title.trim() && { title: text.titleMissing }),
      ...(!draft.content.trim() && { content: text.contentMissing }),
    }
    setErrors(wrong)
    const count = Object.keys(wrong).length
    if (count === 0) return false
    showToast(text.check(count), 'error')
    const first = wrong.title ? 'memo-title' : 'memo-content'
    document.getElementById(first)?.focus()
    return true
  }

  const save = async (event: FormEvent) => {
    event.preventDefault()
    if (saving || refuse()) return
    setSaving(true)
    try {
      if (memo) {
        await changeMemo(memo.id, changedFields(begun, draft))
      } else {
        await once.make(draft, {
          changed: changedFields,
          create: createMemo,
          goOn: changeMemo,
        })
      }
      await client.invalidateQueries(memosQuery)
      showToast(text.saved)
      close()
    } catch (cause) {
      // The dialog stays with what the person has written.
      const isGone =
        cause instanceof ContentRequestError && cause.status === 404
      showToast(isGone ? text.gone : text.saveFailed, 'error')
      setSaving(false)
    }
  }

  return (
    <ModalForm
      changed={Object.keys(changedFields(begun, draft)).length > 0}
      onSubmit={(event) => void save(event)}
    >
      <ModalBody>
        <TextField
          error={errors.title}
          id="memo-title"
          label={text.titleField}
          onChange={({ currentTarget }) => write('title', currentTarget.value)}
          value={draft.title}
        />
        <TextArea
          error={errors.content}
          height="160px"
          id="memo-content"
          label={text.content}
          onChange={(value) => write('content', value)}
          value={draft.content}
        />
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={saving} disabled={saving} type="submit">
          {memo ? text.save : text.add}
        </Button>
      </ModalActions>
    </ModalForm>
  )
}
