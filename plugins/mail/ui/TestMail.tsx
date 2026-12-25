'use client'

import { VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { isEmail } from '@/lib/email'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { type Reason, request, type TestResult } from './api'
import { type SettingsText, settingsText } from './settings-text'

const TO = 'test-mail-to'

interface Props {
  /** What is on screen and may not be saved yet. */
  body: object
  help?: string
}

/** Asks where a test mail is to go. Figma: 280:120532 and 280:120811. */
export function TestMail({
  onClose,
  ...form
}: Props & { onClose: () => void }) {
  const text = settingsText(useLocale()).test
  return (
    <Modal onClose={onClose} title={text.title}>
      <TestForm {...form} text={text} />
    </Modal>
  )
}

const REFUSED: Reason[] = ['mailboxFull', 'refused', 'unknownAddress']

function TestForm({
  body,
  help,
  text,
}: Props & { text: SettingsText['test'] }) {
  const close = useCloseModal()
  const [to, setTo] = useState('')
  const [error, setError] = useState<string>()
  const [failure, setFailure] = useState<string>()
  const [sending, setSending] = useState(false)

  const explain = ({ reason, reply }: TestResult) => {
    const known = reason && REFUSED.includes(reason) ? 'refused' : reason
    const reasons: Partial<Record<Reason, string>> = text.reasons
    return (
      ((known && reasons[known]) ?? text.reasons.failed) +
      (reply ? text.reply(reply) : '')
    )
  }

  const send = async (event: FormEvent) => {
    event.preventDefault()
    if (sending) return
    const address = to.trim()
    if (!isEmail(address)) {
      setError(address ? text.invalid : text.missing)
      document.getElementById(TO)?.focus()
      return
    }
    setSending(true)
    setFailure(undefined)
    try {
      const result = await request<TestResult>('/test', 'POST', {
        ...body,
        to: address,
      })
      if (result.sent) {
        showToast(text.sent(address))
        close()
      } else {
        setFailure(explain(result))
      }
    } catch {
      setFailure(text.reasons.failed)
    }
    setSending(false)
  }

  return (
    <VStack as="form" gap="24px" noValidate onSubmit={send}>
      <VStack gap="16px">
        {failure && (
          <Alert description={failure} title={text.failed} tone="error" />
        )}
        <TextField
          autoComplete="email"
          error={error}
          help={help ?? text.help}
          id={TO}
          inputMode="email"
          label={text.to}
          onChange={({ currentTarget }) => {
            setTo(currentTarget.value)
            setError(undefined)
          }}
          value={to}
        />
      </VStack>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={sending} disabled={sending} type="submit">
          {text.send}
        </Button>
      </ModalActions>
    </VStack>
  )
}
