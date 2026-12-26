'use client'

import { useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { SelectField } from '@/components/common/SelectField'
import { showToast } from '@/lib/toast'

import { type MemberKind, request } from './api'
import type { MembersText } from './members-text'

/** Makes members of another kind. Figma: 56:35278 and 292:151899. */
export function ChangeKind({
  ids,
  kinds,
  now,
  onClose,
  onDone,
  text,
}: {
  ids: string[]
  kinds: MemberKind[]
  /** What one member is. Left out for several. */
  now?: MemberKind
  onClose: () => void
  onDone: (changed: number, skipped: number) => void
  text: MembersText
}) {
  const words = text.changeKind
  return (
    <Modal
      onClose={onClose}
      title={now ? words.title : words.titleOf(ids.length)}
    >
      <Form ids={ids} kinds={kinds} now={now} onDone={onDone} text={text} />
    </Modal>
  )
}

function Form({
  ids,
  kinds,
  now,
  onDone,
  text,
}: Omit<Parameters<typeof ChangeKind>[0], 'onClose'>) {
  const words = text.changeKind
  const close = useCloseModal()
  // It would be of no use to choose what the member is already.
  const [kindId, setKindId] = useState(
    (kinds.find(({ id }) => id !== (now ?? kinds[0]).id) ?? kinds[0]).id,
  )
  const [busy, setBusy] = useState(false)

  const save = async () => {
    if (busy) return
    if (kindId === now?.id) return close()
    setBusy(true)
    try {
      const { changed, skipped } = await request<{
        changed: number
        skipped: number
      }>('/kinds/members', 'POST', { ids, kindId })
      onDone(changed, skipped)
    } catch {
      showToast(words.failed, 'error')
      setBusy(false)
    }
  }

  return (
    <>
      <ModalBody>
        <SelectField
          disabled={busy}
          id="member-kind"
          label={words.label}
          note={now ? words.now(now.name) : words.several}
          onChange={setKindId}
          options={kinds.map(({ id, name }) => ({ label: name, value: id }))}
          value={kindId}
        />
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={busy} disabled={busy} onClick={() => void save()}>
          {words.confirm}
        </Button>
      </ModalActions>
    </>
  )
}
