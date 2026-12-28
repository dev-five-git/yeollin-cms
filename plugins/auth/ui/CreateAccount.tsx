'use client'

import { Text, VStack } from '@devup-ui/react'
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
import { RadioGroup } from '@/components/common/RadioGroup'
import { TextField } from '@/components/common/TextField'
import { useRequestNumber } from '@/lib/make-once'
import { dismissError, showToast } from '@/lib/toast'

import {
  AdministratorError,
  administratorsQuery,
  createAdministrator,
  type Role,
  type TemporaryPassword,
} from './administrators-api'
import type { AdministratorsText } from './administrators-text'

/** The server takes only these, in lowercase. */
const USERNAME = /^[a-z\d]{4,32}$/i

/** Why the server refuses a username, by its code. */
const REFUSALS: Record<string, 'invalid' | 'retired' | 'taken'> = {
  USERNAME_INVALID: 'invalid',
  USERNAME_RETIRED: 'retired',
  USERNAME_TAKEN: 'taken',
}

interface Props {
  onCreated: (created: TemporaryPassword) => void
  text: AdministratorsText
}

/** Figma: 10:39982 and 238:60936. */
export function CreateAccount({
  onClose,
  ...form
}: Props & { onClose: () => void }) {
  return (
    <Modal onClose={onClose} title={form.text.create.title}>
      <AccountForm {...form} />
    </Modal>
  )
}

function AccountForm({ onCreated, text }: Props) {
  const words = text.create
  const close = useCloseModal()
  const [username, setUsername] = useState('')
  const [name, setName] = useState('')
  const [role, setRole] = useState<Role>('user')
  const [errors, setErrors] = useState<{ name?: string; username?: string }>({})
  const [pending, setPending] = useState(false)
  const number = useRequestNumber()
  const client = useQueryClient()

  const refuse = (found: typeof errors) => {
    setErrors(found)
    const first = found.username ? 'account-username' : 'account-name'
    document.getElementById(first)?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    const found = {
      name: name.trim() ? undefined : words.errors.name,
      username: !username.trim()
        ? words.errors.username
        : USERNAME.test(username.trim())
          ? undefined
          : words.errors.invalid,
    }
    if (found.name || found.username) return refuse(found)

    setErrors({})
    setPending(true)
    try {
      const created = await createAdministrator(
        { name: name.trim(), role, username: username.trim() },
        number,
      )
      // Of an answer that got lost before.
      dismissError()
      onCreated(created)
    } catch (error) {
      setPending(false)
      // It may be there already.
      void client.invalidateQueries(administratorsQuery)
      const refusal =
        error instanceof AdministratorError && REFUSALS[error.code ?? '']
      if (refusal) {
        refuse({ username: words.errors[refusal] })
      } else {
        showToast(words.failed, 'error')
      }
    }
  }

  return (
    <ModalForm
      changed={Boolean(username || name) || role !== 'user'}
      onSubmit={submit}
    >
      <ModalBody>
        <TextField
          autoCapitalize="none"
          autoComplete="off"
          error={errors.username}
          help={words.usernameHelp}
          id="account-username"
          label={words.username}
          maxLength={32}
          onChange={({ currentTarget }) => {
            setUsername(currentTarget.value)
            setErrors({ ...errors, username: undefined })
          }}
          spellCheck={false}
          value={username}
        />
        <TextField
          autoComplete="off"
          error={errors.name}
          id="account-name"
          label={words.name}
          maxLength={50}
          onChange={({ currentTarget }) => {
            setName(currentTarget.value)
            setErrors({ ...errors, name: undefined })
          }}
          value={name}
        />
        <VStack gap="10px">
          <Text color="$title" typography="body600">
            {text.columns.role}
          </Text>
          <RadioGroup
            label={text.columns.role}
            name="account-role"
            onChange={setRole}
            options={[
              { label: text.roles.admin, value: 'admin' },
              { label: text.roles.user, value: 'user' },
            ]}
            value={role}
          />
        </VStack>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {words.note}
        </Text>
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={pending} disabled={pending} type="submit">
          {words.submit}
        </Button>
      </ModalActions>
    </ModalForm>
  )
}
