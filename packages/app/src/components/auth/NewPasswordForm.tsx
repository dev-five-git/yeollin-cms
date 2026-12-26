'use client'

import { Text, VStack } from '@devup-ui/react'
import { type FormEvent, useEffect, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { PasswordField } from '@/components/common/PasswordField'
import type { Locale } from '@/lib/locale'
import { secretForm } from '@/lib/secret-form'
import type { Credentials } from '@/lib/session'

const TEXT = {
  en: {
    confirm: 'Confirm new password',
    confirmPlaceholder: 'Enter it once more',
    errors: {
      confirm: 'This does not match the new password.',
      next: 'Enter at least 12 characters.',
      same: 'Choose a password that differs from the temporary one.',
    },
    failed: { description: 'Try again in a moment.', title: 'Could not save' },
    help: 'At least 12 characters',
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
      next: '12자 이상 입력하세요.',
      same: '임시 비밀번호와 다른 비밀번호를 입력하세요.',
    },
    failed: {
      description: '잠시 뒤 다시 시도하세요.',
      title: '비밀번호를 바꾸지 못했습니다',
    },
    help: '12자 이상',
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
  /** Resolves to false when the password could not be saved. */
  onSubmit: (newPassword: string) => Promise<boolean>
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

    const found: typeof errors = {}
    if ([...next].length < 12) found.next = text.errors.next
    else if (next === credentials.password) found.next = text.errors.same
    else if (next !== confirm) found.confirm = text.errors.confirm
    setErrors(found)
    if (found.next || found.confirm) {
      document
        .getElementById(found.next ? 'new-password' : 'confirm-password')
        ?.focus()
      return
    }

    setPending(true)
    if (await onSubmit(next)) return
    setPending(false)
    setFailed(true)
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
