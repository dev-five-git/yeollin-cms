'use client'

import { Flex, Text } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { showToast } from '@/lib/toast'

import {
  changeRedirect,
  createRedirect,
  type Redirect,
  type RedirectDraft,
  RedirectError,
  redirectListKey,
} from './api'
import { type RedirectsText, refusalOf } from './redirects-text'

/** The server decides. This is for both fields to tell at once what is wrong. */
const DESTINATION = /^(\/(?!\/)|https:\/\/[^/?#\s])\S*$/

interface Props {
  onGone: () => void
  onSaved: () => void
  /** Left out for a new one. */
  redirect?: Redirect
  text: RedirectsText
}

/** Figma: 10:39384 and 238:67671. */
export function RedirectDialog({
  onClose,
  ...form
}: Props & { onClose: () => void }) {
  const { redirect, text } = form
  return (
    <Modal onClose={onClose} title={redirect ? text.dialog.edit : text.add}>
      <RedirectForm {...form} />
    </Modal>
  )
}

function RedirectForm({ onGone, onSaved, redirect, text }: Props) {
  const words = text.dialog
  const close = useCloseModal()
  const [begun] = useState<RedirectDraft>(
    redirect ?? { destinationPath: '', enabled: true, sourcePath: '' },
  )
  const [draft, setDraft] = useState(begun)
  const [errors, setErrors] = useState<{ from?: string; to?: string }>({})
  const [pending, setPending] = useState(false)
  const once = useMakeOnce<RedirectDraft>(redirectListKey)

  const refuse = (found: typeof errors) => {
    setErrors(found)
    const first = found.from ? 'redirect-from' : 'redirect-to'
    document.getElementById(first)?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    const wanted: RedirectDraft = {
      destinationPath: draft.destinationPath.trim(),
      enabled: draft.enabled,
      sourcePath: draft.sourcePath.trim(),
    }
    const to = DESTINATION.test(wanted.destinationPath)
      ? undefined
      : text.refusals.DESTINATION_INVALID
    if (!wanted.sourcePath) return refuse({ from: text.sourceMissing, to })

    setErrors({})
    setPending(true)
    try {
      if (redirect) await changeRedirect(redirect.id, changed(redirect, wanted))
      else {
        await once.make(wanted, {
          changed: changedFields,
          create: createRedirect,
          goOn: changeRedirect,
        })
      }
      onSaved()
    } catch (error) {
      setPending(false)
      const answer =
        error instanceof RedirectError ? error : new RedirectError(0)
      const refusal = refusalOf(answer, text)
      if (answer.status === 404) onGone()
      else if (!refusal) showToast(text.saveFailed, 'error')
      // The server tells what is wrong with the old address first.
      else if (answer.code.startsWith('SOURCE_')) refuse({ from: refusal, to })
      else if (answer.code === 'REDIRECT_LOOP') {
        refuse({ to: `${refusal} ${text.another}` })
      } else refuse({ to: refusal })
    }
  }

  return (
    <ModalForm
      changed={Object.keys(changed(begun, draft)).length > 0}
      onSubmit={submit}
    >
      <ModalBody>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.note}
        </Text>
        <TextField
          autoCapitalize="none"
          autoComplete="off"
          error={errors.from}
          id="redirect-from"
          label={text.columns.from}
          onChange={({ currentTarget }) => {
            setDraft({ ...draft, sourcePath: currentTarget.value })
            setErrors({ ...errors, from: undefined })
          }}
          spellCheck={false}
          value={draft.sourcePath}
        />
        <TextField
          autoCapitalize="none"
          autoComplete="off"
          error={errors.to}
          id="redirect-to"
          label={text.columns.to}
          note={errors.to ? undefined : text.refusals.DESTINATION_INVALID}
          onChange={({ currentTarget }) => {
            setDraft({ ...draft, destinationPath: currentTarget.value })
            setErrors({ ...errors, to: undefined })
          }}
          spellCheck={false}
          value={draft.destinationPath}
        />
        <Flex>
          <LabeledCheckbox
            checked={draft.enabled}
            onChange={(enabled) => setDraft({ ...draft, enabled })}
          >
            {words.use}
          </LabeledCheckbox>
        </Flex>
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={pending} disabled={pending} type="submit">
          {redirect ? words.save : words.add}
        </Button>
      </ModalActions>
    </ModalForm>
  )
}

/** Only what is different, so nothing else goes back to how it was. */
function changed(
  before: RedirectDraft,
  after: RedirectDraft,
): Partial<RedirectDraft> {
  return {
    ...(after.sourcePath !== before.sourcePath && {
      sourcePath: after.sourcePath,
    }),
    ...(after.destinationPath !== before.destinationPath && {
      destinationPath: after.destinationPath,
    }),
    ...(after.enabled !== before.enabled && { enabled: after.enabled }),
  }
}
