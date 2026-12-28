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
import { useEarlyForm } from '@/lib/early-form'
import { type Locale, useLocale } from '@/lib/locale'
import { duration, type Lock } from '@/lib/lock'
import { returnPath } from '@/lib/return-path'
import { secretForm } from '@/lib/secret-form'
import { type Credentials, signIn, type SignInResult } from '@/lib/session'
import { setupQuery } from '@/lib/setup'
import type { Enrollment } from '@/lib/two-step'

import { AuthCard } from './AuthCard'
import { NewPasswordForm } from './NewPasswordForm'
import { RequiredTwoStep } from './RequiredTwoStep'
import { TwoStepForm } from './TwoStepForm'

/** Why someone has to sign in again. */
const REASONS = ['expired', 'restored', 'restoring'] as const
type Reason = (typeof REASONS)[number]

const TEXT = {
  en: {
    addressRefused: {
      description: 'Ask an administrator to allow it.',
      title: 'This IP address is not allowed',
    },
    locked: ({ lockMinutes, maxAttempts }) => ({
      description: `Try again in ${duration(lockMinutes, 'en')}.`,
      title: `Locked after ${maxAttempts} failed attempts`,
    }),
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
      restored: {
        description: 'Sign in with the username and password of that time.',
        title: 'The site has gone back to the backup',
        tone: 'success',
      },
      restoring: {
        description:
          'The site is going back to a backup. Sign in again once that is done.',
        title: 'The admin is under maintenance',
        tone: 'warning',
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
    addressRefused: {
      description: '관리자에게 허용 IP 등록을 요청하세요.',
      title: '허용되지 않은 IP에서 접속했습니다',
    },
    locked: ({ lockMinutes, maxAttempts }) => ({
      description: `${duration(lockMinutes, 'ko')} 뒤에 다시 시도하세요.`,
      title: `로그인을 ${maxAttempts}번 실패해 잠겼습니다`,
    }),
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
      restored: {
        description: '백업할 때의 아이디와 비밀번호로 로그인하세요.',
        title: '백업으로 복원했습니다',
        tone: 'success',
      },
      restoring: {
        description: '백업을 복원하고 있습니다. 끝나면 다시 로그인하세요.',
        title: 'Admin은 점검 상태입니다',
        tone: 'warning',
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
    addressRefused: { description: string; title: string }
    locked: (lock: Lock) => { description: string; title: string }
    notices: Record<
      Reason | 'failed' | 'invalid' | 'temporaryExpired',
      AlertProps
    >
    password: string
    signIn: string
    username: string
  }
>

type Outcome =
  | Extract<SignInResult, { status: 'addressRefused' }>
  | { lock: Lock; status: 'locked' }
  | { status: 'failed' | 'invalid' | 'restoring' | 'temporaryExpired' }

type Step = { credentials: Credentials } &
  /** With a recovery code if the app that was connected no longer works. */
  (
    | { enrollment: Enrollment; name: 'setup'; recoveryCode?: string }
    /** Locked if earlier codes already used up the limit. */
    | { disconnected?: boolean; lock?: Lock; name: 'code' }
    | { name: 'password' }
  )

/** Why this page opened, if it was not to sign in for the first time. */
interface Arrival {
  reason?: Reason
  /** Address that may not use the admin. Empty if it is not known. */
  refusedAddress?: string
}

const FIRST_TIME: Arrival = {}
let arrival: Arrival | undefined

/** Read once, because the address bar forgets a refused address. */
function readArrival(): Arrival {
  if (!arrival) {
    const query = new URLSearchParams(window.location.search)
    const reason = query.get('reason')
    const address = query.get('address') ?? ''
    arrival = {
      reason: REASONS.find((known) => known === reason),
      refusedAddress:
        reason === 'address'
          ? // Anyone can write a link, so show nothing but an address.
            (/^[\da-f.:]{2,45}$/i.exec(address)?.[0] ?? '')
          : undefined,
    }
  }
  return arrival
}
const readArrivalOnServer = () => FIRST_TIME
const subscribe = () => () => {}

function noticeOf(outcome: Outcome, locale: Locale): AlertProps {
  const text = TEXT[locale]
  if (outcome.status === 'locked') {
    return { ...text.locked(outcome.lock), tone: 'error' }
  }
  if (outcome.status !== 'addressRefused') return text.notices[outcome.status]
  const { description, title } = text.addressRefused
  return {
    description: outcome.address
      ? `${outcome.address} · ${description}`
      : description,
    title,
    tone: 'error',
  }
}

/** Figma: CM-01 (10:20759). */
export function SignInForm() {
  const locale = useLocale()
  const text = TEXT[locale]
  const router = useRouter()
  // A fresh install has nobody to sign in as.
  const setupRequired = useQuery(setupQuery).data
  const { reason, refusedAddress } = useSyncExternalStore(
    subscribe,
    readArrival,
    readArrivalOnServer,
  )
  const [result, setResult] = useState<Outcome | null>(null)
  const [pending, setPending] = useState(false)
  /** What is still missing after the password was right. */
  const [step, setStep] = useState<Step | null>(null)
  const unlockTimer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const early = useEarlyForm()

  useEffect(() => () => clearTimeout(unlockTimer.current), [])
  useEffect(() => {
    if (setupRequired) router.replace('/setup')
  }, [router, setupRequired])

  // Loading the page again asks the server again, also after an administrator
  // allowed the address.
  const refused = refusedAddress !== undefined
  useEffect(() => {
    if (refused) {
      window.history.replaceState(
        window.history.state,
        '',
        window.location.pathname,
      )
    }
  }, [refused])

  const outcome: Outcome | null =
    result ??
    (refused ? { address: refusedAddress, status: 'addressRefused' } : null)
  const blocked =
    outcome?.status === 'locked' || outcome?.status === 'addressRefused'
  const notice = outcome
    ? noticeOf(outcome, locale)
    : reason && !pending
      ? text.notices[reason]
      : null

  const enter = () => {
    router.push(returnPath(window.location.search, window.location.origin))
    router.refresh()
  }
  /** Each sign-in takes a recovery code until an app is connected again. */
  const enterToConnect = () => {
    router.push('/account/two-step')
    router.refresh()
  }
  const setUp = (
    { newPassword, password, username }: Credentials,
    enrollment: Enrollment,
    recoveryCode?: string,
  ) =>
    setStep({
      // The new password is saved by now and signs in from here on.
      credentials: { password: newPassword ?? password, username },
      enrollment,
      name: 'setup',
      recoveryCode,
    })

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const credentials = {
      password: String(form.get('password')),
      username: String(form.get('username')),
    }
    setResult(null)
    setPending(true)
    // Once someone is in, the button stays off until the next page is there.
    if ((await proceed(credentials)) !== 'signedIn') setPending(false)
  }

  /** Sign in as far as these credentials reach. */
  const proceed = async (credentials: Credentials) => {
    const answer = await signIn(credentials)
    if (answer.status === 'signedIn') enter()
    else if (answer.status === 'passwordRequired')
      setStep({ credentials, name: 'password' })
    else if (answer.status === 'codeRequired')
      setStep({ credentials, name: 'code' })
    else if (answer.status === 'codeDisconnected')
      setStep({ credentials, disconnected: true, name: 'code' })
    else if (answer.status === 'codeLocked')
      setStep({ credentials, lock: answer.lock, name: 'code' })
    else if (answer.status === 'setupRequired')
      setUp(credentials, answer.enrollment)
    // The form for a new password says so itself.
    else if (
      answer.status !== 'passwordRefused' &&
      (answer.status !== 'failed' || !step)
    )
      refuseStep(answer)
    return answer.status
  }

  const refuse = (answer: SignInResult) => {
    if (answer.status === 'locked') {
      setResult({ lock: answer.lock, status: 'locked' })
      unlockTimer.current = setTimeout(
        () => setResult(null),
        answer.lock.lockMinutes * 60_000,
      )
    } else if (
      answer.status === 'addressRefused' ||
      answer.status === 'invalid' ||
      answer.status === 'restoring' ||
      answer.status === 'temporaryExpired'
    ) {
      setResult(answer)
    } else {
      setResult({ status: 'failed' })
    }
  }

  const refuseStep = (answer: SignInResult) => {
    setStep(null)
    refuse(answer)
  }

  if (step?.name === 'setup') {
    return (
      <AuthCard centered dense locale={locale} width="600px">
        <RequiredTwoStep
          credentials={step.credentials}
          enrollment={step.enrollment}
          locale={locale}
          onLeave={() => setStep(null)}
          onRefused={refuseStep}
          onSignedIn={enter}
          recoveryCode={step.recoveryCode}
        />
      </AuthCard>
    )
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
          disconnected={step.disconnected}
          locale={locale}
          lock={step.lock}
          onBack={() => setStep(null)}
          onRefused={refuseStep}
          onSetup={(enrollment, recoveryCode) =>
            setUp(step.credentials, enrollment, recoveryCode)
          }
          onSignedIn={(disconnected) =>
            disconnected ? enterToConnect() : enter()
          }
        />
      </AuthCard>
    )
  }

  return (
    <AuthCard locale={locale}>
      <Text as="h1" color="$title" m="0" typography="h1">
        {text.signIn}
      </Text>
      <VStack
        {...secretForm}
        ref={early}
        as="form"
        gap={['28px', '24px']}
        onSubmit={submit}
      >
        <VStack gap="16px">
          <TextField
            autoCapitalize="none"
            autoComplete="username"
            disabled={blocked}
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
            disabled={blocked}
            id="password"
            label={text.password}
            name="password"
            placeholder={text.password}
            required
          />
        </VStack>
        <Button
          aria-busy={pending}
          disabled={blocked || pending}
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
