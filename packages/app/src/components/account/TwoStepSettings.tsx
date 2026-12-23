'use client'

import { Flex, Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { useQuery } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { PageBody } from '@/components/layout/PageBody'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { showToast } from '@/lib/toast'
import {
  type Enrollment,
  enrollmentQuery,
  isoDate,
  startEnrollment,
  turnOff,
  useRefreshCurrentUser,
} from '@/lib/two-step'

import { accountText } from './account-text'
import { ConnectApp } from './ConnectApp'
import { PasswordPrompt } from './PasswordPrompt'
import { RecoveryCodes } from './RecoveryCodes'

/** Figma: CM-03 (10:21074). */
export function TwoStepSettings() {
  const locale = useLocale()
  const page = accountText(locale)
  const text = page.twoStep
  const router = useRouter()
  const user = useCurrentUser()
  const refreshUser = useRefreshCurrentUser()

  const [prompt, setPrompt] = useState<'remove' | 'replace' | null>(null)
  const [replacement, setReplacement] = useState<
    (Enrollment & { password: string }) | null
  >(null)
  const [codes, setCodes] = useState<string[] | null>(null)

  const enabledAt = user?.otpEnabledAt
  const first = useQuery({
    ...enrollmentQuery,
    enabled: Boolean(user) && !enabledAt && !codes,
  })
  const enrollment = replacement ?? (enabledAt ? null : first.data)

  const body = () => {
    if (!user) return null
    if (codes) {
      return (
        <RecoveryCodes
          codes={codes}
          onDone={() => {
            showToast(text.done)
            router.push('/account')
          }}
          text={text}
        />
      )
    }
    if (enrollment) {
      return (
        <ConnectApp
          enrollment={enrollment}
          onConnected={(recoveryCodes) => {
            setCodes(recoveryCodes)
            setReplacement(null)
            void refreshUser()
          }}
          password={replacement?.password}
          text={text}
          username={user.username}
        />
      )
    }
    if (!enabledAt) {
      return first.isError ? (
        <Card title={text.title}>
          <Alert title={text.loadFailed} tone="error" />
          <Flex>
            <Button onClick={() => void first.refetch()} variant="secondary">
              {text.retry}
            </Button>
          </Flex>
        </Card>
      ) : null
    }
    return (
      <Card aside={<Badge tone="success">{text.on}</Badge>} title={text.title}>
        <Text color="$text" typography="body">
          {text.connected(isoDate(enabledAt))}
        </Text>
        <Flex gap="12px">
          <Button
            icon={
              <Flex color="$caption">
                <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={() => setPrompt('replace')}
            variant="secondary"
          >
            {text.replace.open}
          </Button>
          <Button onClick={() => setPrompt('remove')} variant="secondary">
            {text.remove.confirm}
          </Button>
        </Flex>
      </Card>
    )
  }

  return (
    <PageBody
      back={{ href: '/account', label: page.title }}
      narrow
      title={text.pageTitle}
    >
      {body()}
      {prompt && (
        <PasswordPrompt
          confirm={text[prompt].confirm}
          danger={prompt === 'remove'}
          description={text[prompt].description}
          onClose={() => setPrompt(null)}
          onSubmit={async (password) => {
            if (prompt === 'replace') {
              const answer = await startEnrollment(password)
              if ('refusal' in answer) return answer.refusal
              setReplacement({ ...answer.data, password })
            } else {
              const answer = await turnOff(password)
              if ('refusal' in answer) return answer.refusal
              await refreshUser()
              showToast(text.remove.done)
              router.push('/account')
            }
            setPrompt(null)
          }}
          text={text}
          title={text[prompt].title}
        />
      )}
    </PageBody>
  )
}
