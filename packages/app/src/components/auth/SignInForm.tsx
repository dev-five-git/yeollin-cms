'use client'

import { Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import {
  type FormEvent,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react'

import { Alert, type AlertProps } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { PasswordField } from '@/components/common/PasswordField'
import { TextField } from '@/components/common/TextField'
import { type Locale, useLocale } from '@/lib/locale'
import { returnPath } from '@/lib/return-path'
import { type Credentials, signIn } from '@/lib/session'
import { setupQuery } from '@/lib/setup'

import { AuthCard } from './AuthCard'
import { NewPasswordForm } from './NewPasswordForm'
import { TwoStepForm } from './TwoStepForm'

/** Matches the server's throttle window. */
const LOCK_MS = 5 * 60 * 1000

const TEXT = {
  en: {
    notices: {
      expired: {
        description: 'Sign in again to return to the page you were on.',
        title: 'Your session has expired',
        tone: 'info',
      },
      failed: {
        description: 'Try again in a moment.',
        title: 'Could not sign in',
        tone: 'error',
      },
      invalid: { title: 'Incorrect username or password', tone: 'error' },
      locked: {
        description: 'Try again in 5 minutes.',
        title: 'Locked after 5 failed attempts',
        tone: 'error',
      },
      temporaryExpired: {
        description: 'Ask another administrator for a new one.',
        title: 'The temporary password has expired',
        tone: 'error',
      },
    },
    password: 'Password',
    signIn: 'Sign in',
    username: 'Username',
  },
  ko: {
    notices: {
      expired: {
        description: '다시 로그인하면 보던 화면으로 돌아갑니다.',
        title: '로그인이 만료되었습니다',
        tone: 'info',
      },
      failed: {
        description: '잠시 뒤 다시 시도하세요.',
        title: '로그인하지 못했습니다',
        tone: 'error',
      },
      invalid: { title: '아이디 또는 비밀번호가 맞지 않습니다', tone: 'error' },
      locked: {
        description: '5분 뒤에 다시 시도하세요.',
        title: '로그인을 5번 실패해 잠겼습니다',
        tone: 'error',
      },
      temporaryExpired: {
        description: '다른 관리자에게 새로 받으세요.',
        title: '임시 비밀번호의 기한이 지났습니다',
        tone: 'error',
      },
    },
    password: '비밀번호',
    signIn: '로그인',
    username: '아이디',
  },
} satisfies Record<
  Locale,
  {
    notices: Record<'expired' | Outcome, AlertProps>
    password: string
    signIn: string
    username: string
  }
>

type Outcome = 'failed' | 'invalid' | 'locked' | 'temporaryExpired'

const subscribe = () => () => {}
const readExpired = () =>
  new URLSearchParams(window.location.search).get('reason') === 'expired'
const readExpiredOnServer = () => false

/** Figma: CM-01 (10:20759). */
export function SignInForm() {
  const locale = useLocale()
  const text = TEXT[locale]
  const router = useRouter()
  // A fresh install has nobody to sign in as.
  const setupRequired = useQuery(setupQuery).data
  const expired = useSyncExternalStore(
    subscribe,
    readExpired,
    readExpiredOnServer,
  )
  const [outcome, setOutcome] = useState<Outcome | null>(null)
  const [pending, setPending] = useState(false)
  /** What is still missing after the password was right. */
  const [step, setStep] = useState<{
    credentials: Credentials
    name: 'code' | 'codeLocked' | 'password'
  } | null>(null)
  const unlockTimer = useRef<ReturnType<typeof setTimeout>>(undefined)

  useEffect(() => () => clearTimeout(unlockTimer.current), [])
  useEffect(() => {
    if (setupRequired) router.replace('/setup')
  }, [router, setupRequired])

  const locked = outcome === 'locked'
  const notice = outcome
    ? text.notices[outcome]
    : expired && !pending
      ? text.notices.expired
      : null

  const enter = () => {
    router.push(returnPath(window.location.search, window.location.origin))
    router.refresh()
  }

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const credentials = {
      password: String(form.get('password')),
      username: String(form.get('username')),
    }
    setOutcome(null)
    setPending(true)
    await proceed(credentials)
    setPending(false)
  }

  /** Sign in as far as these credentials reach. False when it failed. */
  const proceed = async (credentials: Credentials): Promise<boolean> => {
    const { status } = await signIn(credentials)
    if (status === 'signedIn') enter()
    else if (status === 'passwordRequired')
      setStep({ credentials, name: 'password' })
    else if (status === 'codeRequired') setStep({ credentials, name: 'code' })
    else if (status === 'codeLocked')
      setStep({ credentials, name: 'codeLocked' })
    else if (status === 'failed' && step) return false
    else {
      setStep(null)
      setOutcome(status === 'codeInvalid' ? 'failed' : status)
      if (status === 'locked')
        unlockTimer.current = setTimeout(() => setOutcome(null), LOCK_MS)
    }
    return true
  }

  if (step?.name === 'password') {
    return (
      <AuthCard centered dense locale={locale}>
        <NewPasswordForm
          credentials={step.credentials}
          locale={locale}
          onLeave={() => setStep(null)}
          onSubmit={(newPassword) =>
            proceed({ ...step.credentials, newPassword })
          }
        />
      </AuthCard>
    )
  }
  if (step) {
    return (
      <AuthCard dense locale={locale}>
        <TwoStepForm
          credentials={step.credentials}
          locale={locale}
          locked={step.name === 'codeLocked'}
          onBack={() => setStep(null)}
          onRefused={() => {
            setStep(null)
            setOutcome('invalid')
          }}
          onSignedIn={enter}
        />
      </AuthCard>
    )
  }

  return (
    <AuthCard locale={locale}>
      <Text as="h1" color="$title" m="0" typography="h1">
        {text.signIn}
      </Text>
      <VStack as="form" gap={['28px', '24px']} onSubmit={submit}>
        <VStack gap="16px">
          <TextField
            autoCapitalize="none"
            autoComplete="username"
            disabled={locked}
            id="username"
            label={text.username}
            name="username"
            placeholder={text.username}
            required
            spellCheck={false}
            type="text"
          />
          <PasswordField
            autoComplete="current-password"
            disabled={locked}
            id="password"
            label={text.password}
            name="password"
            placeholder={text.password}
            required
          />
        </VStack>
        <Button
          aria-busy={pending}
          disabled={locked || pending}
          fullWidth
          type="submit"
        >
          {text.signIn}
        </Button>
        {notice && <Alert {...notice} />}
      </VStack>
    </AuthCard>
  )
}
