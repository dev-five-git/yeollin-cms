'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { HouseIcon } from '@phosphor-icons/react/dist/ssr/House'
import { useRouter } from 'next/navigation'

import { Button } from '@/components/common/Button'
import { toHome } from '@/lib/home'
import { useLocale } from '@/lib/locale'
import { usePageTitle } from '@/lib/page-title'

import { ERROR_CODES, type ErrorKind, errorText, retryPage } from './error-text'
import { ErrorIcon } from './ErrorIcon'

/** Stands in for a page inside the admin. Figma: CM-08 (10:22861). */
export function ErrorPage({ kind }: { kind: ErrorKind }) {
  const locale = useLocale()
  const router = useRouter()
  const text = errorText(locale)
  usePageTitle(text.titles[kind])

  return (
    <VStack
      alignItems="center"
      gap="16px"
      lang={locale}
      pb={['152px', '168px']}
      pt={['140px', '152px']}
      px={['16px', '24px', '40px']}
      textAlign="center"
    >
      <ErrorIcon kind={kind} />
      <Text color="$caption" typography="body600">
        {ERROR_CODES[kind]}
      </Text>
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {text.titles[kind]}
      </Text>
      <Flex flexWrap="wrap" gap="12px" justifyContent="center">
        {kind === 'failed' && (
          <Button
            icon={
              <Flex color="$caption">
                <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={retryPage}
            variant="secondary"
          >
            {text.retry}
          </Button>
        )}
        <Button
          icon={<HouseIcon aria-hidden="true" size={20} />}
          onClick={() => router.push('/')}
        >
          {toHome(locale)}
        </Button>
      </Flex>
    </VStack>
  )
}
