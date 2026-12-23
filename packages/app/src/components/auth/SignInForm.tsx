'use client'

import { VStack } from '@devup-ui/react'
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
import { returnPath } from '@/lib/return-path'

/** Matches the server's throttle window. */
const LOCK_MS = 5 * 60 * 1000
const REFRESH_TOKEN_MAX_AGE = 60 * 60 * 24 * 7

const NOTICES = {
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
} satisfies Record<string, AlertProps>

type Outcome = Exclude<keyof typeof NOTICES, 'expired'>

const subscribe = () => () => {}
const readExpired = () =>
  new URLSearchParams(window.location.search).get('reason') === 'expired'
const readExpiredOnServer = () => false

export function SignInForm() {
  const router = useRouter()
  const expired = useSyncExternalStore(
    subscribe,
    readExpired,
    readExpiredOnServer,
  )
  const [outcome, setOutcome] = useState<Outcome | null>(null)
  const [pending, setPending] = useState(false)
  const unlockTimer = useRef<ReturnType<typeof setTimeout>>(undefined)

  useEffect(() => () => clearTimeout(unlockTimer.current), [])

  const locked = outcome === 'locked'
  const notice = outcome
    ? NOTICES[outcome]
    : expired && !pending
      ? NOTICES.expired
      : null

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    setOutcome(null)
    setPending(true)

    try {
      const response = await fetch('/api/auth/login', {
        body: JSON.stringify({
          password: form.get('password'),
          username: form.get('username'),
        }),
        headers: { 'Content-Type': 'application/json' },
        method: 'POST',
      })

      if (response.status === 429) {
        setOutcome('locked')
        unlockTimer.current = setTimeout(() => setOutcome(null), LOCK_MS)
        return
      }
      if (!response.ok) {
        setOutcome(response.status === 401 ? 'invalid' : 'failed')
        return
      }

      const token = await response.json()
      document.cookie = `access_token=${token.access_token}; path=/; max-age=${token.expires_in}; samesite=lax`
      document.cookie = `refresh_token=${token.refresh_token}; path=/; max-age=${REFRESH_TOKEN_MAX_AGE}; samesite=lax`
      router.push(returnPath(window.location.search, window.location.origin))
      router.refresh()
    } catch {
      setOutcome('failed')
    } finally {
      setPending(false)
    }
  }

  return (
    <VStack as="form" gap={['28px', '24px']} onSubmit={submit}>
      <VStack gap="16px">
        <TextField
          autoCapitalize="none"
          autoComplete="username"
          disabled={locked}
          id="username"
          label="아이디"
          name="username"
          placeholder="아이디"
          required
          spellCheck={false}
          type="text"
        />
        <PasswordField
          autoComplete="current-password"
          disabled={locked}
          id="password"
          label="비밀번호"
          name="password"
          placeholder="비밀번호"
          required
        />
      </VStack>
      <Button
        aria-busy={pending}
        disabled={locked || pending}
        fullWidth
        type="submit"
      >
        로그인
      </Button>
      {notice && <Alert {...notice} />}
    </VStack>
  )
}
