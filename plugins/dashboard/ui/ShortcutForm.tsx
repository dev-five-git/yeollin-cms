'use client'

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
import { changedFields } from '@/lib/make-once'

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
  const [begun] = useState({
    address: initial?.address ?? '',
    name: initial?.name ?? '',
  })
  const [values, setValues] = useState(begun)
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
    <ModalForm
      changed={Object.keys(changedFields(begun, values)).length > 0}
      onSubmit={submit}
    >
      <ModalBody gap="24px">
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
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button type="submit">{initial ? text.apply : text.add}</Button>
      </ModalActions>
    </ModalForm>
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
