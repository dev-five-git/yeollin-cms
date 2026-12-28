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
import { SelectField } from '@/components/common/SelectField'
import { TextArea } from '@/components/common/TextArea'
import { ContentRequestError } from '@/lib/content'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  type EraseReason,
  REASONS,
  request,
  type UpcomingDisposal,
} from './api'
import type { DisposalText } from './disposal-text'

const DETAIL = 'erase-detail'
const REASON = 'erase-reason'
const MOST_LETTERS = 200

interface EraseDialogProps {
  line: UpcomingDisposal
  onClose: () => void
  /** Whether it was this time. The night or someone else may have been faster. */
  onErased: (isNew: boolean) => void
  text: DisposalText
}

/** Erases something before its day. Figma: 292:161355, 292:161575, and 305:183729. */
export function EraseDialog(props: EraseDialogProps) {
  const [busy, setBusy] = useState(false)
  return (
    <Modal
      describedBy="erase-note"
      locked={busy}
      long
      onClose={props.onClose}
      role="alertdialog"
      title={props.text.erase.title}
    >
      <EraseForm {...props} busy={busy} onBusy={setBusy} />
    </Modal>
  )
}

function EraseForm({
  busy,
  line: { id, kind, until, warning },
  onBusy,
  onErased,
  text,
}: EraseDialogProps & {
  busy: boolean
  onBusy: (busy: boolean) => void
}) {
  const locale = useLocale()
  const close = useCloseModal()
  const words = text.erase
  const [reason, setReason] = useState<'' | EraseReason>('')
  const [detail, setDetail] = useState('')
  const [checked, setChecked] = useState(false)
  const detailMissing = reason === 'other' && !detail.trim()

  const erase = async () => {
    if (busy) return
    setChecked(true)
    if (!reason || detailMissing) {
      document.getElementById(reason ? DETAIL : REASON)?.focus()
      return
    }
    onBusy(true)
    try {
      await request('/erase', 'POST', {
        detail: reason === 'other' ? detail.trim() : undefined,
        id,
        kind,
        reason,
        until,
      })
      onErased(true)
      close()
    } catch (cause) {
      if (cause instanceof ContentRequestError && cause.status === 404) {
        onErased(false)
        close()
        return
      }
      showToast(words.failed, 'error')
      onBusy(false)
    }
  }

  return (
    <>
      <ModalBody>
        <VStack id="erase-note">
          <Alert
            description={warning[locale]}
            title={words.final}
            tone="error"
          />
        </VStack>
        <VStack gap="8px">
          <SelectField
            disabled={busy}
            error={checked && !reason ? words.reasonMissing : undefined}
            help={words.reasonHelp}
            id={REASON}
            label={words.reason}
            onChange={(value) => {
              setReason(value as '' | EraseReason)
              setChecked(false)
            }}
            options={[
              { label: words.unchosen, value: '' },
              ...REASONS.map((value) => ({
                label: text.reasons[value],
                value,
              })),
            ]}
            value={reason}
          />
          {reason === 'other' && (
            <TextArea
              error={checked && detailMissing ? words.detailMissing : undefined}
              height="96px"
              hideLabel
              id={DETAIL}
              label={words.detail}
              maxLength={MOST_LETTERS}
              note={words.detailNote}
              onChange={setDetail}
              placeholder={words.detailExample}
              value={detail}
            />
          )}
        </VStack>
      </ModalBody>
      <ModalActions>
        <Button disabled={busy} onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void erase()}
          variant="danger"
        >
          {busy ? words.confirming : words.confirm}
        </Button>
      </ModalActions>
      <ModalGuard changed={reason !== '' || detail !== ''} />
    </>
  )
}
