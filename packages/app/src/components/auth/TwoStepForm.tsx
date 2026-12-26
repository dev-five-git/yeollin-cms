'use client'

import { Text, VStack } from '@devup-ui/react'
import { ArrowLeftIcon } from '@phosphor-icons/react/dist/ssr/ArrowLeft'
import { type FormEvent, useEffect, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { CodeInput } from '@/components/common/CodeInput'
import { TextField } from '@/components/common/TextField'
import type { Locale } from '@/lib/locale'
import { duration, type Lock } from '@/lib/lock'
import { secretForm } from '@/lib/secret-form'
import { type Credentials, signIn, type SignInResult } from '@/lib/session'
import type { Enrollment } from '@/lib/two-step'

const TEXT = {
  en: {
    app: {
      description: 'Enter the 6-digit code from your authenticator app.',
      empty: 'Enter all 6 digits.',
      invalid: (remaining: number) =>
        `The code is wrong or has expired. Attempts left: ${remaining}`,
      label: '6-digit code',
      switch: 'Use a recovery code',
      title: 'Two-step verification',
    },
    back: 'Back to sign-in',
    confirm: 'Confirm',
    disconnected: {
      description:
        'The server has another signing key now, so your app is disconnected. Sign in with a recovery code and connect the app again.',
      lost: 'If you have no recovery codes, ask another administrator to reset your two-step verification. If nobody can sign in, ask whoever runs the server to recover an administrator.',
      title: 'Codes from your app do not work',
    },
    failed: {
      description: 'Try again in a moment.',
      title: 'Could not sign in',
    },
    locked: ({ lockMinutes, maxAttempts }: Lock) => ({
      description: `Sign in again in ${duration(lockMinutes, 'en')}.`,
      title: `Locked after ${maxAttempts} failed attempts`,
    }),
    recovery: {
      description:
        'Enter one of the recovery codes you received when you set up two-step verification. Each code works once.',
      empty: 'Enter a recovery code.',
      invalid: (remaining: number) =>
        `The recovery code is wrong or already used. Attempts left: ${remaining}`,
      label: 'Recovery code',
      lost: 'If you have no recovery codes, ask another administrator to reset your two-step verification.',
      switch: 'Use the app instead',
      title: 'Sign in with a recovery code',
    },
  },
  ko: {
    app: {
      description: 'OTP 앱에 뜬 6자리 번호를 입력하세요.',
      empty: '6자리 번호를 모두 입력하세요.',
      invalid: (remaining: number) =>
        `번호가 맞지 않거나 만료되었습니다. 남은 시도 ${remaining}번`,
      label: '6자리 번호',
      switch: '복구 코드로 로그인',
      title: '2단계 인증',
    },
    back: '로그인으로 돌아가기',
    confirm: '확인',
    disconnected: {
      description:
        '서버의 비밀 키가 바뀌어 앱과의 연결이 끊겼습니다. 복구 코드로 로그인한 뒤 앱을 다시 연결하세요.',
      lost: '복구 코드도 없으면 다른 관리자에게 2단계 인증 초기화를 요청하세요. 아무도 로그인할 수 없으면 서버를 관리하는 사람에게 관리자 복구를 요청하세요.',
      title: 'OTP 앱의 번호를 쓸 수 없습니다',
    },
    failed: {
      description: '잠시 뒤 다시 시도하세요.',
      title: '로그인하지 못했습니다',
    },
    locked: ({ lockMinutes, maxAttempts }: Lock) => ({
      description: `${duration(lockMinutes, 'ko')} 뒤에 다시 로그인하세요.`,
      title: `인증을 ${maxAttempts}번 실패해 잠겼습니다`,
    }),
    recovery: {
      description:
        '2단계 인증을 등록할 때 받은 복구 코드 중 하나를 입력하세요. 한 번 쓴 코드는 다시 쓸 수 없습니다.',
      empty: '복구 코드를 입력하세요.',
      invalid: (remaining: number) =>
        `복구 코드가 맞지 않거나 이미 썼습니다. 남은 시도 ${remaining}번`,
      label: '복구 코드',
      lost: '복구 코드도 없으면 다른 관리자에게 2단계 인증 초기화를 요청하세요.',
      switch: 'OTP 번호로 입력',
      title: '복구 코드로 로그인',
    },
  },
}

/** Second step of signing in. Figma: CM-02 (10:20960), and 340:198545 without the app. */
export function TwoStepForm({
  credentials,
  disconnected: disconnectedBefore = false,
  locale,
  lock: lockBefore,
  onBack,
  onRefused,
  onSetup,
  onSignedIn,
}: {
  /** Sent again with the code, so the server keeps no half-finished sign-in. */
  credentials: Credentials
  /** The app no longer works, so only a recovery code helps. */
  disconnected?: boolean
  locale: Locale
  /** Earlier attempts already used up the limit. */
  lock?: Lock
  onBack: () => void
  /** The password or the address stopped working in the meantime. */
  onRefused: (answer: SignInResult) => void
  /** The recovery code is right, but nobody gets in here without an app. */
  onSetup: (enrollment: Enrollment, recoveryCode: string) => void
  /** Whether an app should be connected next. */
  onSignedIn: (disconnected: boolean) => void
}) {
  const text = TEXT[locale]
  const [disconnected, setDisconnected] = useState(disconnectedBefore)
  const [method, setMethod] = useState<'app' | 'recovery'>(
    disconnectedBefore ? 'recovery' : 'app',
  )
  const [code, setCode] = useState('')
  const [error, setError] = useState<string>()
  const [failed, setFailed] = useState(false)
  const [lock, setLock] = useState(lockBefore)
  const locked = Boolean(lock)
  const [pending, setPending] = useState(false)
  const step = text[method]

  useEffect(() => {
    document.getElementById(`two-step-${method}`)?.focus()
  }, [method])

  const change = (value: string) => {
    setCode(value)
    setError(undefined)
  }
  const refuse = (reason: string) => {
    setError(reason)
    // Selected, so the next digit starts over.
    const field = document.getElementById(`two-step-${method}`)
    if (field instanceof HTMLInputElement) field.select()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending || locked) return
    setFailed(false)
    if (method === 'app' ? code.length < 6 : !code.trim())
      return refuse(step.empty)

    setPending(true)
    const result = await signIn(
      credentials,
      method === 'app' ? { otpCode: code } : { recoveryCode: code },
    )
    if (result.status === 'signedIn') return onSignedIn(disconnected)
    if (result.status === 'setupRequired')
      return onSetup(result.enrollment, code)
    setPending(false)
    if (result.status === 'codeInvalid') refuse(step.invalid(result.remaining))
    else if (result.status === 'codeLocked') {
      setCode('')
      setError(undefined)
      setLock(result.lock)
    } else if (result.status === 'codeDisconnected') {
      // The server has got another key since this page was opened.
      change('')
      setDisconnected(true)
      setMethod('recovery')
    } else if (result.status === 'failed') setFailed(true)
    else onRefused(result)
  }

  return (
    <>
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {step.title}
      </Text>
      <VStack {...secretForm} as="form" gap="24px" noValidate onSubmit={submit}>
        {disconnected && (
          <Alert
            description={text.disconnected.description}
            title={text.disconnected.title}
            tone="warning"
          />
        )}
        <Text
          color="$text"
          id="two-step-description"
          typography="body"
          wordBreak="keep-all"
        >
          {step.description}
        </Text>
        {method === 'app' ? (
          <CodeInput
            describedBy="two-step-description"
            disabled={locked}
            error={error}
            id="two-step-app"
            label={step.label}
            onChange={change}
            value={code}
          />
        ) : (
          <TextField
            autoCapitalize="characters"
            autoComplete="off"
            disabled={locked}
            error={error}
            id="two-step-recovery"
            label={step.label}
            maxLength={20}
            onChange={(event) => change(event.target.value)}
            placeholder={step.label}
            spellCheck={false}
            type="text"
            value={code}
          />
        )}
        <Button
          aria-busy={pending}
          disabled={locked || pending}
          fullWidth
          type="submit"
        >
          {text.confirm}
        </Button>
        {!locked && !disconnected && (
          <Button
            fullWidth
            onClick={() => {
              change('')
              setFailed(false)
              setMethod(method === 'app' ? 'recovery' : 'app')
            }}
            variant="text"
          >
            {step.switch}
          </Button>
        )}
        <Button
          fullWidth
          icon={<ArrowLeftIcon aria-hidden="true" size={20} />}
          onClick={onBack}
          variant="text"
        >
          {text.back}
        </Button>
        {lock && <Alert {...text.locked(lock)} tone="error" />}
        {failed && <Alert {...text.failed} tone="error" />}
        {method === 'recovery' && !locked && (
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {disconnected ? text.disconnected.lost : text.recovery.lost}
          </Text>
        )}
      </VStack>
    </>
  )
}
