'use client'

import { Flex, keyframes, Text, VStack } from '@devup-ui/react'
import { CircleNotchIcon } from '@phosphor-icons/react/dist/ssr/CircleNotch'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { useEffect, useRef, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { SelectField } from '@/components/common/SelectField'
import { TextArea } from '@/components/common/TextArea'
import type { ExportReason } from '@/lib/export-reason'
import { useLocale } from '@/lib/locale'

import { exportText } from './export-text'

const spin = keyframes({ to: { transform: 'rotate(360deg)' } })

const MAX_DETAIL = 200

interface ExportDialogProps<Reason extends string> {
  /** How much the list has, such as "문의 1,204건". Nothing until it is known. */
  amount?: string
  /** Why a reason is asked for, if it is not about what someone sent. */
  note?: string
  onClose: () => void
  /** Makes the file. Refuses if it could not, or if the dialog was closed. */
  onExport: (
    reason: Reason,
    detail: string,
    signal: AbortSignal,
  ) => Promise<void>
  /** What people can choose, if it is not why they need what someone sent. */
  reasons?: Record<Reason, string>
}

/** Asks why personal data leaves the CMS. Figma: MD-03 (237:58939). */
export function ExportDialog<Reason extends string = ExportReason>(
  props: ExportDialogProps<Reason>,
) {
  const { title } = exportText(useLocale())
  return (
    <Modal describedBy="export-note" onClose={props.onClose} title={title}>
      <ExportForm {...props} />
    </Modal>
  )
}

function ExportForm<Reason extends string>({
  amount,
  note,
  onExport,
  reasons,
}: ExportDialogProps<Reason>) {
  const words = exportText(useLocale())
  const choices: Record<string, string> = reasons ?? words.reasons
  const closeModal = useCloseModal()
  const running = useRef<AbortController>(null)
  // Whoever closes the dialog does not want the file any more.
  useEffect(() => () => running.current?.abort(), [])
  const close = () => {
    running.current?.abort()
    closeModal()
  }
  const [reason, setReason] = useState<'' | Reason>('')
  const [detail, setDetail] = useState('')
  const [checked, setChecked] = useState(false)
  const [state, setState] = useState<'busy' | 'failed' | 'ready'>('ready')
  const busy = state === 'busy'
  const detailMissing = reason === 'other' && detail.trim() === ''

  const submit = async () => {
    if (busy) return
    setChecked(true)
    if (!reason || detailMissing) {
      document
        .getElementById(reason ? 'export-detail' : 'export-reason')
        ?.focus()
      return
    }
    setState('busy')
    const run = new AbortController()
    running.current = run
    try {
      await onExport(reason, detail.trim(), run.signal)
      closeModal()
    } catch {
      // The page behind the dialog cannot show it.
      if (!run.signal.aborted) setState('failed')
    }
  }

  return (
    <>
      <ModalBody>
        <VStack gap="4px" id="export-note">
          <Text
            aria-live="polite"
            color="$title"
            typography="body600"
            wordBreak="keep-all"
          >
            {amount ? words.amount(amount) : words.counting}
          </Text>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {note ?? words.note}
          </Text>
        </VStack>
        <SelectField
          disabled={busy}
          error={checked && !reason ? words.reasonMissing : undefined}
          id="export-reason"
          label={words.reason}
          onChange={(value) => setReason(value as '' | Reason)}
          options={[
            { label: words.unchosen, value: '' },
            ...Object.entries(choices).map(([value, label]) => ({
              label,
              value,
            })),
          ]}
          value={reason}
        />
        <TextArea
          error={checked && detailMissing ? words.detailMissing : undefined}
          id="export-detail"
          label={words.detail}
          maxLength={MAX_DETAIL}
          note={words.detailNote}
          onChange={setDetail}
          optional={reason === 'other' ? undefined : words.optional}
          value={detail}
        />
        {state === 'failed' && <Alert title={words.failed} tone="error" />}
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {words.cancel}
        </Button>
        <Button
          aria-busy={busy}
          disabled={busy}
          icon={
            busy ? (
              <Flex
                _motionReduce={{ animationDuration: '4s' }}
                animation={`${spin} 1s linear infinite`}
              >
                <CircleNotchIcon aria-hidden="true" size={20} />
              </Flex>
            ) : (
              <DownloadSimpleIcon aria-hidden="true" size={20} />
            )
          }
          onClick={() => void submit()}
        >
          {words.confirm}
        </Button>
      </ModalActions>
    </>
  )
}
