'use client'

import { Flex, Text, VStack } from '@devup-ui/react'

import { AuthCard } from '@/components/auth/AuthCard'
import { Button } from '@/components/common/Button'
import { useLocale } from '@/lib/locale'
import { usePageTitle } from '@/lib/page-title'

import { ERROR_CODES, type ErrorKind, errorText, retryPage } from './error-text'
import { ErrorIcon } from './ErrorIcon'

/** Error without the admin menu around it. Figma: CM-08 (212:47704). */
export function ErrorCard({ kind }: { kind: ErrorKind }) {
  const locale = useLocale()
  const text = errorText(locale)
  const failed = kind === 'failed'
  usePageTitle(text.titles[kind])

  return (
    <AuthCard centered dense locale={locale}>
      <Flex>
        <ErrorIcon kind={kind} />
      </Flex>
      <VStack gap="8px">
        <Text color="$caption" typography="body600">
          {ERROR_CODES[kind]}
        </Text>
        <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
          {text.titles[kind]}
        </Text>
      </VStack>
      <VStack gap="8px">
        {failed && (
          <Button fullWidth onClick={retryPage}>
            {text.retry}
          </Button>
        )}
        <Button
          fullWidth
          onClick={() => window.location.assign('/signin')}
          variant={failed ? 'secondary' : 'primary'}
        >
          {text.signIn}
        </Button>
      </VStack>
    </AuthCard>
  )
}
