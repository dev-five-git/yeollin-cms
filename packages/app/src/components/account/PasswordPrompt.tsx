'use client'

import { Text } from '@devup-ui/react'
import { type FormEvent, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { PasswordField } from '@/components/common/PasswordField'
import type { Refusal } from '@/lib/two-step'

import { refusalText, type TwoStepText } from './account-text'

/** Ask for the password once more before a sensitive change. */
export function PasswordPrompt({
  onClose,
  title,
  ...form
}: PasswordFormProps & { onClose: () => void; title: string }) {
  return (
    <Modal onClose={onClose} title={title}>
      <PasswordForm {...form} />
    </Modal>
  )
}

interface PasswordFormProps {
  confirm: string
  danger: boolean
  description: string
  /** Returns why the change was refused, or nothing once it is done. */
  onSubmit: (password: string) => Promise<Refusal | undefined>
  text: TwoStepText
}

function PasswordForm({
  confirm,
  danger,
  description,
  onSubmit,
  text,
}: PasswordFormProps) {
  const close = useCloseModal()
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string>()
  const [pending, setPending] = useState(false)

  // The dialog focuses its close button on its own.
  useEffect(() => {
    document.getElementById('prompt-password')?.focus()
  }, [])

  const refuse = (reason: string) => {
    setError(reason)
    document.getElementById('prompt-password')?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    if (!password) return refuse(text.passwordEmpty)

    setPending(true)
    const refusal = await onSubmit(password)
    if (!refusal) return close()
    setPending(false)
    refuse(refusalText(refusal, text))
  }

  return (
    <ModalForm changed={false} onSubmit={submit}>
      <ModalBody>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {description}
        </Text>
        <PasswordField
          autoComplete="current-password"
          error={error}
          id="prompt-password"
          label={text.password}
          onChange={(event) => {
            setPassword(event.target.value)
            setError(undefined)
          }}
          placeholder={text.password}
          value={password}
        />
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          aria-busy={pending}
          disabled={pending}
          type="submit"
          variant={danger ? 'danger' : 'primary'}
        >
          {confirm}
        </Button>
      </ModalActions>
    </ModalForm>
  )
}
