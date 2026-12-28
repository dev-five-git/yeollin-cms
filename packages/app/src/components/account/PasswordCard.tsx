'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { InfoRow, InfoTable } from '@/components/common/InfoTable'
import { PasswordField } from '@/components/common/PasswordField'
import { useEarlyForm } from '@/lib/early-form'
import { passwordProblem } from '@/lib/password-rule'
import { secretForm } from '@/lib/secret-form'
import { changePassword } from '@/lib/session'
import { showToast } from '@/lib/toast'

import type { accountText } from './account-text'

const EMPTY = { confirm: '', current: '', next: '' }

type FieldName = keyof typeof EMPTY

export function PasswordCard({
  text,
  username,
}: {
  text: ReturnType<typeof accountText>['password']
  username?: string
}) {
  const [values, setValues] = useState(EMPTY)
  const [errors, setErrors] = useState<Partial<Record<FieldName, string>>>({})
  const [notice, setNotice] = useState('')
  const [pending, setPending] = useState(false)

  const form = useEarlyForm((name, value) => {
    if (name in EMPTY) setValues((current) => ({ ...current, [name]: value }))
  })

  const refuse = (found: Partial<Record<FieldName, string>>) => {
    setErrors(found)
    const first = (['current', 'next', 'confirm'] as const).find(
      (name) => found[name],
    )
    if (first) document.getElementById(`password-${first}`)?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    setNotice('')

    const found: Partial<Record<FieldName, string>> = {}
    if (!values.current) found.current = text.errors.current
    const problem = passwordProblem(values.next, { username })
    if (problem) found.next = text.errors[problem]
    else if (values.next === values.current) found.next = text.errors.same
    else if (values.next !== values.confirm) found.confirm = text.errors.confirm
    if (Object.keys(found).length) return refuse(found)

    setErrors({})
    setPending(true)
    const outcome = await changePassword(values.current, values.next)
    setPending(false)
    if (outcome === 'changed') {
      setValues(EMPTY)
      showToast(text.done)
    } else if (outcome === 'mismatch') {
      refuse({ current: text.errors.mismatch })
    } else if (outcome === 'refused') {
      // Only the server knows the email.
      refuse({ next: text.errors.ofAccount })
    } else {
      setNotice(
        outcome === 'failed' ? text.errors.failed : text.errors.locked(outcome),
      )
    }
  }

  const field = (name: FieldName) => ({
    error: errors[name],
    hideLabel: true,
    id: `password-${name}`,
    label: text[name],
    name,
    onChange: (event: { target: { value: string } }) => {
      const { value } = event.target
      setValues((current) => ({ ...current, [name]: value }))
      setErrors((current) => ({ ...current, [name]: undefined }))
    },
    placeholder: text[name],
    value: values[name],
  })

  return (
    <Card title={text.title}>
      <VStack
        {...secretForm}
        ref={form}
        as="form"
        gap="16px"
        noValidate
        onSubmit={submit}
      >
        {/* Lets password managers know which account this belongs to. */}
        <input
          autoComplete="username"
          hidden
          name="username"
          readOnly
          value={username ?? ''}
        />
        <InfoTable>
          <InfoRow control="password-current" label={text.current}>
            <Box maxW="480px" w="100%">
              <PasswordField
                {...field('current')}
                autoComplete="current-password"
              />
            </Box>
          </InfoRow>
          <InfoRow control="password-next" label={text.next}>
            <Box maxW="480px" w="100%">
              <PasswordField
                {...field('next')}
                autoComplete="new-password"
                help={text.help}
              />
            </Box>
          </InfoRow>
          <InfoRow control="password-confirm" label={text.confirm}>
            <Box maxW="480px" w="100%">
              <PasswordField
                {...field('confirm')}
                autoComplete="new-password"
              />
            </Box>
          </InfoRow>
        </InfoTable>
        {notice && <Alert title={notice} tone="error" />}
        <Flex
          alignItems={['flex-start', 'center']}
          flexDirection={['column', 'row']}
          gap="12px"
        >
          <Button aria-busy={pending} disabled={pending} type="submit">
            {text.submit}
          </Button>
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {text.note}
          </Text>
        </Flex>
      </VStack>
    </Card>
  )
}
