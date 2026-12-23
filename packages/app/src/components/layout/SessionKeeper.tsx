'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { lastRenewed, lastUsed, markUsed } from '@/lib/activity'
import { type Locale, useLocale } from '@/lib/locale'
import { leaveExpiredSession, renewSession, signOut } from '@/lib/session'

/** How long before the end the warning opens. */
const WARNING_MS = 60_000
/** Well below the lifetime of an access token and the server's own limit. */
const RENEW_MS = 5 * 60_000
const RETRY_MS = 60_000

const ACTIVITY = ['keydown', 'pointerdown', 'pointermove', 'wheel'] as const

const TEXT = {
  en: {
    left: 'Time left',
    seconds: (count: number) => `${count} seconds left`,
    signOut: 'Sign out',
    stay: 'Stay signed in',
    title: 'You will be signed out in 1 minute',
    unsaved: 'Anything you have not saved will be lost.',
  },
  ko: {
    left: '남은 시간',
    seconds: (count: number) => `${count}초 남았습니다`,
    signOut: '로그아웃',
    stay: '계속 사용',
    title: '1분 뒤 자동으로 로그아웃됩니다',
    unsaved: '저장하지 않은 내용은 사라집니다.',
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

    // The server says so when a session has ended, whoever ended it.
    const request = window.fetch
    window.fetch = async (...args) => {
      const response = await request(...args)
      if (response.status === 401 && response.headers.has('WWW-Authenticate'))
        leave()
      return response
    }

    return () => {
      clearInterval(timer)
      for (const type of ACTIVITY)
        window.removeEventListener(type, use, { capture: true })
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
    <VStack gap="24px">
      <Text
        color="$text"
        id="session-warning"
        typography="body"
        wordBreak="keep-all"
      >
        {text.unsaved}
      </Text>
      <VStack alignItems="center" aria-hidden="true" gap="4px">
        <Text color="$title" fontVariantNumeric="tabular-nums" typography="h1">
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
      <ModalActions>
        <Button onClick={() => void signOut()} variant="secondary">
          {text.signOut}
        </Button>
        <Button id="session-stay" onClick={close}>
          {text.stay}
        </Button>
      </ModalActions>
    </VStack>
  )
}
