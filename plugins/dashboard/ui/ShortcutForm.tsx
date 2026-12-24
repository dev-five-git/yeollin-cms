'use client'

import { VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  useCloseModal,
  useFirstFocus,
} from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'

import { isAddress, type Shortcut } from './api'
import type { DashboardText } from './dashboard-text'

interface ShortcutFormProps {
  /** The shortcut to change, or nothing to add one. */
  initial?: Shortcut
  onDone: (shortcut: Omit<Shortcut, 'id'>) => void
  text: DashboardText['setup']
}

function Fields({ initial, onDone, text }: ShortcutFormProps) {
  const close = useCloseModal()
  useFirstFocus('shortcut-name')
  const [values, setValues] = useState({
    address: initial?.address ?? '',
    name: initial?.name ?? '',
  })
  const [errors, setErrors] = useState<{ address?: string; name?: string }>({})

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const name = values.name.trim()
    const address = values.address.trim()
    const found = {
      address: isAddress(address) ? undefined : text.addressError,
      name: name ? undefined : text.nameError,
    }
    setErrors(found)
    if (found.name || found.address) {
      document
        .getElementById(found.name ? 'shortcut-name' : 'shortcut-address')
        ?.focus()
      return
    }
    onDone({ address, name, shown: initial?.shown ?? true })
    close()
  }

  const field = (key: 'address' | 'name') => ({
    error: errors[key],
    id: `shortcut-${key}`,
    label: text[key],
    onChange: (event: { target: { value: string } }) => {
      const { value } = event.target
      setValues((current) => ({ ...current, [key]: value }))
      setErrors((current) => ({ ...current, [key]: undefined }))
    },
    value: values[key],
  })

  return (
    <VStack as="form" gap="24px" noValidate onSubmit={submit}>
      <VStack gap="24px">
        <TextField {...field('name')} autoComplete="off" maxLength={50} />
        <TextField
          {...field('address')}
          autoCapitalize="none"
          autoComplete="off"
          help={text.addressHelp}
          inputMode="url"
          maxLength={2000}
          spellCheck={false}
        />
      </VStack>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button type="submit">{initial ? text.apply : text.add}</Button>
      </ModalActions>
    </VStack>
  )
}

export function ShortcutForm({
  onClose,
  ...props
}: ShortcutFormProps & { onClose: () => void }) {
  const { initial, text } = props
  return (
    <Modal onClose={onClose} title={initial ? text.changeTitle : text.addTitle}>
      <Fields {...props} />
    </Modal>
  )
}
