'use client'

import { Text } from '@devup-ui/react'
import { useState } from 'react'

import { accountText } from '@/components/account/account-text'
import { ConnectApp } from '@/components/account/ConnectApp'
import { RecoveryCodes } from '@/components/account/RecoveryCodes'
import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import type { Locale } from '@/lib/locale'
import { type Credentials, signIn, type SignInResult } from '@/lib/session'
import type { Enrollment } from '@/lib/two-step'

/**
 * Connects an app before the session starts, because everyone needs one: the first, or
 * another one if the server cannot check its codes anymore.
 * Figma: CM-03 (238:74875, 340:200065).
 */
export function RequiredTwoStep({
  credentials,
  enrollment: { enrollment, secret },
  locale,
  onLeave,
  onRefused,
  onSignedIn,
  recoveryCode,
}: {
  /** Sent again with the code, so there is no session until then. */
  credentials: Credentials
  enrollment: Enrollment
  locale: Locale
  onLeave: () => void
  /** The password or the address stopped working in the meantime. */
  onRefused: (answer: SignInResult) => void
  onSignedIn: () => void
  /** Stands in for the app that no longer works. Used up once another one is connected. */
  recoveryCode?: string
}) {
  const text = accountText(locale).twoStep
  const [codes, setCodes] = useState<string[] | null>(null)
  const { leave, ...required } = text.required

  return (
    <>
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {text.pageTitle}
      </Text>
      {codes ? (
        // Nobody should leave without the codes, so this only goes on.
        <RecoveryCodes
          codes={codes}
          framed={false}
          onDone={onSignedIn}
          text={text}
        />
      ) : (
        <>
          {recoveryCode ? (
            <Alert
              description={text.disconnected.required}
              title={text.disconnected.title}
              tone="warning"
            />
          ) : (
            <Alert
              description={required.description}
              title={required.title}
              tone="info"
            />
          )}
          <ConnectApp
            onConfirm={async (otpCode) => {
              const answer = await signIn(credentials, {
                enrollment,
                otpCode,
                recoveryCode,
              })
              if (answer.status === 'signedIn') {
                return { data: { recoveryCodes: answer.recoveryCodes ?? [] } }
              }
              if (answer.status === 'codeInvalid') return { refusal: 'code' }
              if (answer.status !== 'failed') onRefused(answer)
              return { refusal: 'failed' }
            }}
            onConnected={setCodes}
            secret={secret}
            text={text}
            username={credentials.username}
          />
          <Button fullWidth onClick={onLeave} variant="text">
            {leave}
          </Button>
        </>
      )}
    </>
  )
}
