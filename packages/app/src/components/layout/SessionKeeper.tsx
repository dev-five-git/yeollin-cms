'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import {
  endedSince,
  isUploading,
  lastRenewed,
  lastUsed,
  markUsed,
} from '@/lib/activity'
import { type Locale, useLocale } from '@/lib/locale'
import { watchesRestore } from '@/lib/restore'
import {
  goToSignIn,
  leaveExpiredSession,
  leaveForRestore,
  leaveRefusedAddress,
  renewSession,
  signOut,
} from '@/lib/session'

/** How long before the end the warning opens. */
const WARNING_MS = 60_000
/** Well below the lifetime of an access token and the server's own limit. */
const RENEW_MS = 5 * 60_000
const RETRY_MS = 60_000

/** What a person does on purpose. Moving the mouse is not enough. */
const ACTIVITY = ['keydown', 'pointerdown', 'touchmove', 'wheel'] as const

const TEXT = {
  en: {
    left: 'Time left',
    seconds: (count: number) => `${count} seconds left`,
    signOut: 'Sign out',
    stay: 'Stay signed in',
    title: 'You will be signed out soon',
    unsaved: 'Unsaved changes will be lost when you are signed out.',
  },
  ko: {
    left: '남은 시간',
    seconds: (count: number) => `${count}초 남았습니다`,
    signOut: '로그아웃',
    stay: '계속 사용',
    title: '곧 자동으로 로그아웃됩니다',
    unsaved: '로그아웃되면 저장하지 않은 내용은 사라집니다.',
  },
}

/**
 * Keeps the session going while the page is used, warns before it ends, and
 * leaves once it has. Figma: CM-07 (10:22632).
 */
export function SessionKeeper({ idleSeconds }: { idleSeconds: number }) {
  const locale = useLocale()
  /** Seconds left while the warning is open. */
  const [left, setLeft] = useState<number | null>(null)

  useEffect(() => {
    const limit = idleSeconds * 1000
    const idle = () => Date.now() - lastUsed()
    const openedAt = Date.now()
    let leaving = false
    let triedAt = 0

    const leave = () => {
      if (leaving) return
      leaving = true
      void leaveExpiredSession()
    }
    const renew = async () => {
      triedAt = Date.now()
      // A failed request says nothing about the session, so try again later.
      const alive = await renewSession().catch(() => true)
      if (!alive) leave()
    }

    if (!lastUsed()) markUsed()

    const check = () => {
      if (leaving) return
      // Another tab ended the session. The cookies may belong to the next
      // person by now, so leave without touching them.
      const ending = endedSince(openedAt)
      if (ending) {
        leaving = true
        return goToSignIn(ending)
      }

      if (isUploading() || watchesRestore()) markUsed()
      const rest = limit - idle()
      if (rest <= 0) return leave()
      if (rest <= WARNING_MS) return setLeft(Math.ceil(rest / 1000))
      setLeft(null)

      const now = Date.now()
      if (
        lastUsed() > lastRenewed() &&
        now - lastRenewed() >= RENEW_MS &&
        now - triedAt >= RETRY_MS
      )
        void renew()
    }
    check()
    const timer = setInterval(check, 1000)

    // Once the warning is open, only its buttons count as an answer.
    const use = () => {
      if (Date.now() - lastUsed() >= 1000 && idle() < limit - WARNING_MS)
        markUsed()
    }
    for (const type of ACTIVITY)
      window.addEventListener(type, use, { capture: true, passive: true })
    // Timers slow down in tabs out of sight; these events do not wait.
    window.addEventListener('storage', check)
    window.addEventListener('pageshow', check)

    // The server says so when a session has ended, whoever ended it, when the admin may
    // not be used from here anymore, or when it goes back to a backup.
    const request = window.fetch
    window.fetch = async (...args) => {
      const response = await request(...args)
      // That page knows what to do.
      if (watchesRestore()) return response
      if (response.status === 503 && !leaving) {
        const answer = await response
          .clone()
          .json()
          .catch(() => null)
        if (answer?.code === 'RESTORING') {
          leaving = true
          void leaveForRestore('restoring')
        }
      }
      if (response.status === 401 && response.headers.has('WWW-Authenticate'))
        leave()
      if (response.status === 403 && !leaving) {
        const answer = await response
          .clone()
          .json()
          .catch(() => null)
        if (answer?.code === 'ADDRESS_NOT_ALLOWED') {
          leaving = true
          leaveRefusedAddress(answer.address)
        }
      }
      return response
    }

    return () => {
      clearInterval(timer)
      for (const type of ACTIVITY)
        window.removeEventListener(type, use, { capture: true })
      window.removeEventListener('storage', check)
      window.removeEventListener('pageshow', check)
      window.fetch = request
    }
  }, [idleSeconds])

  if (left === null) return null
  return (
    <Modal
      describedBy="session-warning"
      onClose={() => {
        markUsed()
        setLeft(null)
      }}
      role="alertdialog"
      small
      // Closing it means to go on.
      stays
      title={TEXT[locale].title}
    >
      <Warning left={left} locale={locale} />
    </Modal>
  )
}

function Warning({ left, locale }: { left: number; locale: Locale }) {
  const text = TEXT[locale]
  const close = useCloseModal()

  // The dialog focuses its X button on its own.
  useEffect(() => {
    document.getElementById('session-stay')?.focus()
  }, [])

  return (
    <>
      <ModalBody gap="24px">
        <Text
          color="$text"
          id="session-warning"
          typography="body"
          wordBreak="keep-all"
        >
          {text.unsaved}
        </Text>
        <VStack alignItems="center" aria-hidden="true" gap="4px">
          <Text
            color="$title"
            fontVariantNumeric="tabular-nums"
            typography="h1"
          >
            {`00:${String(Math.min(left, 59)).padStart(2, '0')}`}
          </Text>
          <Text color="$caption" typography="caption">
            {text.left}
          </Text>
        </VStack>
        {/* Read out every 15 seconds. Every second would never stop talking. */}
        <Box
          aria-live="polite"
          clipPath="inset(50%)"
          h="1px"
          overflow="hidden"
          pos="absolute"
          w="1px"
        >
          {text.seconds(Math.ceil(left / 15) * 15)}
        </Box>
      </ModalBody>
      <ModalActions>
        <Button onClick={() => void signOut()} variant="secondary">
          {text.signOut}
        </Button>
        <Button id="session-stay" onClick={close}>
          {text.stay}
        </Button>
      </ModalActions>
    </>
  )
}
