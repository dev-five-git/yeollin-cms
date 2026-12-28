'use client'

import { VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalGuard,
  useCloseModal,
} from '@/components/common/Modal'
import { TextArea } from '@/components/common/TextArea'
import { ContentRequestError } from '@/lib/content'
import { daysBefore } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'
import { parts } from '@/plugin-parts/member'

import {
  type EndedMembership,
  type MemberDetail,
  type MemberRow,
  request,
} from './api'
import type { DetailText } from './detail-text'
import type { MembersText } from './members-text'

const MOST_LETTERS = 200
const REASON = 'leave-reason'

/** Ends a membership for someone. Figma: 56:35607, 292:155329, and 292:171462. */
export function LeaveDialog({
  leaving,
  member,
  onClose,
  onGone,
  onLeft,
  text,
  words,
}: {
  leaving: NonNullable<MemberDetail['leaving']>
  member: MemberRow
  onClose: () => void
  /** The person is no member anymore. */
  onGone: () => void
  onLeft: (ended: EndedMembership) => void
  text: MembersText
  words: DetailText
}) {
  const own = words.leave
  const locale = useLocale()
  /** Services may take some seconds, and closing the dialog would not stop anything. */
  const [busy, setBusy] = useState(false)
  const [reason, setReason] = useState('')
  const [checked, setChecked] = useState(false)
  const { barredUntil, eraseOn } = leaving

  const leave = async () => {
    if (busy) return
    setChecked(true)
    if (!reason.trim()) return document.getElementById(REASON)?.focus()
    setBusy(true)
    try {
      onLeft(
        await request<EndedMembership>(`/accounts/${member.id}/leave`, 'POST', {
          reason: reason.trim(),
        }),
      )
    } catch (cause) {
      // The answer to the first time got lost, or someone else was faster.
      if (
        cause instanceof ContentRequestError &&
        [404, 409].includes(cause.status)
      )
        return onGone()
      showToast(own.failed, 'error')
      setBusy(false)
    }
  }

  return (
    <Modal
      describedBy="leave-note"
      locked={busy}
      long
      onClose={onClose}
      role="alertdialog"
      title={own.title(member.name ?? words.nameless)}
    >
      <ModalBody>
        <VStack gap="16px" id="leave-note">
          <Alert
            description={[
              eraseOn ? own.keptUntil(daysBefore(eraseOn, 1)) : own.eraseNow,
              ...Object.values(parts).map(({ stays }) => stays[locale]),
              !barredUntil && own.again,
              member.username && own.username,
            ]
              .filter(Boolean)
              .join(' ')}
            title={own.final}
            tone="error"
          />
          {barredUntil && (
            <Alert
              description={own.barredText}
              title={own.barred(barredUntil)}
              tone="warning"
            />
          )}
        </VStack>
        <TextArea
          error={checked && !reason.trim() ? own.reasonMissing : undefined}
          height="96px"
          help={own.reasonHelp}
          id={REASON}
          label={own.reason}
          maxLength={MOST_LETTERS}
          note={own.reasonNote}
          onChange={setReason}
          placeholder={own.reasonExample}
          value={reason}
        />
      </ModalBody>
      <ModalActions>
        <Cancel disabled={busy}>{text.cancel}</Cancel>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void leave()}
          variant="danger"
        >
          {busy ? own.confirming : own.confirm}
        </Button>
      </ModalActions>
      <ModalGuard changed={reason !== ''} />
    </Modal>
  )
}

function Cancel({
  children,
  disabled,
}: {
  children: string
  disabled: boolean
}) {
  return (
    <Button disabled={disabled} onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}
