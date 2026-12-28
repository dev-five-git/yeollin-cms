'use client'

import { Text, VStack } from '@devup-ui/react'
import { type FormEvent, useEffect, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { PasswordField } from '@/components/common/PasswordField'
import type { Locale } from '@/lib/locale'
import { passwordProblem } from '@/lib/password-rule'
import { secretForm } from '@/lib/secret-form'
import type { Credentials, SignInResult } from '@/lib/session'

const TEXT = {
  en: {
    confirm: 'Confirm new password',
    confirmPlaceholder: 'Enter it once more',
    errors: {
      confirm: 'This does not match the new password.',
      obvious:
        'This password is easy to guess. Do not use only repeated characters or characters in a row.',
      ofAccount:
        'This is the same as your username or email. Enter another password.',
      same: 'Choose a password that differs from the temporary one.',
      short: 'Enter at least 10 characters.',
    },
    failed: { description: 'Try again in a moment.', title: 'Could not save' },
    help: 'At least 10 characters',
    leave: 'Sign out',
    next: 'New password',
    notice: {
      description: 'Choose a new password to go on.',
      title: 'You signed in with a temporary password',
    },
    submit: 'Change password and continue',
    title: 'Set a new password',
  },
  ko: {
    confirm: '새 비밀번호 확인',
    confirmPlaceholder: '한 번 더 입력',
    errors: {
      confirm: '새 비밀번호와 다릅니다.',
      obvious:
        '쉽게 맞힐 수 있는 비밀번호입니다. 같은 글자나 이어지는 글자만 쓰지 마세요.',
      ofAccount: '아이디나 이메일과 똑같습니다. 다른 비밀번호를 입력하세요.',
      same: '임시 비밀번호와 다른 비밀번호를 입력하세요.',
      short: '10자 이상 입력하세요.',
    },
    failed: {
      description: '잠시 뒤 다시 시도하세요.',
      title: '비밀번호를 바꾸지 못했습니다',
    },
    help: '10자 이상',
    leave: '로그아웃',
    next: '새 비밀번호',
    notice: {
      description: '새 비밀번호로 바꿔야 다른 화면으로 갈 수 있어요.',
      title: '임시 비밀번호로 로그인했습니다',
    },
    submit: '비밀번호 바꾸고 계속',
    title: '새 비밀번호 설정',
  },
}

/** Replaces a temporary password. Figma: CM-01 (54:31277). */
export function NewPasswordForm({
  credentials,
  locale,
  onLeave,
  onSubmit,
}: {
  credentials: Credentials
  locale: Locale
  onLeave: () => void
  /** Resolves to what became of it. */
  onSubmit: (newPassword: string) => Promise<SignInResult['status']>
}) {
  const text = TEXT[locale]
  const [next, setNext] = useState('')
  const [confirm, setConfirm] = useState('')
  const [errors, setErrors] = useState<{ confirm?: string; next?: string }>({})
  const [failed, setFailed] = useState(false)
  const [pending, setPending] = useState(false)

  useEffect(() => {
    document.getElementById('new-password')?.focus()
  }, [])

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    setFailed(false)

    const refuse = (found: typeof errors) => {
      setErrors(found)
      document
        .getElementById(found.next ? 'new-password' : 'confirm-password')
        ?.focus()
    }
    const found: typeof errors = {}
    const problem = passwordProblem(next, credentials)
    if (problem) found.next = text.errors[problem]
    else if (next === credentials.password) found.next = text.errors.same
    else if (next !== confirm) found.confirm = text.errors.confirm
    if (found.next || found.confirm) return refuse(found)

    setErrors({})
    setPending(true)
    const outcome = await onSubmit(next)
    if (outcome !== 'failed' && outcome !== 'passwordRefused') return
    setPending(false)
    // Only the server knows the email.
    if (outcome === 'passwordRefused') refuse({ next: text.errors.ofAccount })
    else setFailed(true)
  }

  return (
    <>
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {text.title}
      </Text>
      <Alert {...text.notice} tone="info" />
      <VStack {...secretForm} as="form" gap="24px" noValidate onSubmit={submit}>
        {/* Lets password managers save it for the right account. */}
        <input
          autoComplete="username"
          hidden
          name="username"
          readOnly
          value={credentials.username}
        />
        <VStack gap="16px">
          <PasswordField
            autoComplete="new-password"
            error={errors.next}
            help={text.help}
            id="new-password"
            label={text.next}
            onChange={(event) => {
              setNext(event.target.value)
              setErrors({})
            }}
            placeholder={text.next}
            value={next}
          />
          <PasswordField
            autoComplete="new-password"
            error={errors.confirm}
            id="confirm-password"
            label={text.confirm}
            onChange={(event) => {
              setConfirm(event.target.value)
              setErrors({})
            }}
            placeholder={text.confirmPlaceholder}
            value={confirm}
          />
        </VStack>
        <Button aria-busy={pending} disabled={pending} fullWidth type="submit">
          {text.submit}
        </Button>
        <Button fullWidth onClick={onLeave} variant="text">
          {text.leave}
        </Button>
        {failed && <Alert {...text.failed} tone="error" />}
      </VStack>
    </>
  )
}
