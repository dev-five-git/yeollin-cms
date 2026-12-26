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
  confirmEnrollment,
  type Enrollment,
  enrollmentQuery,
  isoDate,
  startEnrollment,
  turnOff,
  useRefreshCurrentUser,
} from '@/lib/two-step'

import { accountText, type TwoStepText } from './account-text'
import { ConnectApp } from './ConnectApp'
import { PasswordPrompt } from './PasswordPrompt'
import { RecoveryCodes } from './RecoveryCodes'

/** Fewer than this stand out. */
const FEW_CODES = 3

/** Says why the app no longer works, and what each sign-in costs until then. */
function Disconnected({ left, text }: { left: number; text: TwoStepText }) {
  const words = text.disconnected
  if (left === 0) {
    return (
      <Alert description={words.noneLeft} title={words.title} tone="warning" />
    )
  }
  const [before, count, after] = words.left(left)
  return (
    <Alert
      description={words.description}
      more={
        <>
          {' '}
          {before}
          {left < FEW_CODES ? <strong>{count}</strong> : count}
          {after}
        </>
      }
      title={words.title}
      tone="warning"
    />
  )
}

/** Figma: CM-03 (10:21074), and 340:198581 and 354:205723 with an app that no longer works. */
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
  const codesLeft = user?.recoveryCodesLeft ?? undefined
  const isCutOff = codesLeft !== undefined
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
        <Card>
          <ConnectApp
            onConfirm={(code) =>
              confirmEnrollment(
                enrollment.enrollment,
                code,
                replacement?.password,
              )
            }
            onConnected={(recoveryCodes) => {
              setCodes(recoveryCodes)
              setReplacement(null)
              void refreshUser()
            }}
            secret={enrollment.secret}
            text={text}
            username={user.username}
          />
        </Card>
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
      <Card
        aside={
          <Badge tone={isCutOff ? 'warning' : 'success'}>
            {isCutOff ? text.disconnected.badge : text.on}
          </Badge>
        }
        title={text.title}
      >
        <Text color="$text" typography="body">
          {text.connected(isoDate(enabledAt))}
        </Text>
        <Flex
          flexWrap="wrap"
          gap="12px"
          // From 0, the wider padding of the second one would make it wider.
          selectors={{ '& > button': { flex: ['1 1 48px', '0 0 auto'] } }}
        >
          <Button
            icon={
              <Flex color={isCutOff ? 'inherit' : '$caption'}>
                <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={() => setPrompt('replace')}
            variant={isCutOff ? 'primary' : 'secondary'}
          >
            {isCutOff ? text.disconnected.open : text.replace.open}
          </Button>
          <Button
            aria-describedby={user.otpRequired ? 'otp-required' : undefined}
            disabled={user.otpRequired}
            onClick={() => setPrompt('remove')}
            variant="secondary"
          >
            {text.remove.confirm}
          </Button>
        </Flex>
        {user.otpRequired && (
          <Text
            color="$caption"
            id="otp-required"
            typography="caption"
            wordBreak="keep-all"
          >
            {text.required.kept}
          </Text>
        )}
      </Card>
    )
  }

  return (
    <PageBody
      back={{ href: '/account', label: page.title }}
      narrow
      title={text.pageTitle}
    >
      {isCutOff && !codes && <Disconnected left={codesLeft} text={text} />}
      {body()}
      {prompt && (
        <PasswordPrompt
          confirm={text[prompt].confirm}
          danger={prompt === 'remove'}
          description={
            isCutOff && prompt === 'replace'
              ? text.disconnected.question
              : text[prompt].description
          }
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
          }}
          text={text}
          title={
            isCutOff && prompt === 'replace'
              ? text.disconnected.titleOfQuestion
              : text[prompt].title
          }
        />
      )}
    </PageBody>
  )
}
