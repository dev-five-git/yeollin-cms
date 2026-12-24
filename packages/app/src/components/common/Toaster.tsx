'use client'

import { Box, Button, Flex, keyframes, Text } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { InfoIcon } from '@phosphor-icons/react/dist/ssr/Info'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { usePathname } from 'next/navigation'
import { useEffect } from 'react'

import { useLocale } from '@/lib/locale'
import {
  dismissError,
  dismissToast,
  type ToastMessage,
  useToast,
} from '@/lib/toast'

const ICONS = {
  error: WarningCircleIcon,
  info: InfoIcon,
  success: CheckCircleIcon,
}

function ToastIcon({ tone }: Pick<ToastMessage, 'tone'>) {
  const Icon = ICONS[tone]
  return <Icon aria-hidden="true" size={20} />
}

const rise = keyframes({
  from: { opacity: 0, transform: 'translateY(8px)' },
})

/** Shows the latest toast. Figma: 02_Components / Toast (10:4331). */
export function Toaster() {
  const toast = useToast()
  const locale = useLocale()
  const pathname = usePathname()
  useEffect(() => dismissError, [pathname])

  return (
    // Always present, so screen readers announce what appears inside it.
    <Box
      aria-live="polite"
      // A selection bar sets how high it reaches.
      bottom={[
        'max(16px, var(--above-bar, 0px))',
        'max(42px, var(--above-bar, 0px))',
      ]}
      lang={locale}
      left={['16px', 'auto']}
      pos="fixed"
      right={['16px', '40px']}
      zIndex={30}
    >
      {toast && (
        <Flex
          key={toast.id}
          _motionReduce={{ animationDuration: '1ms' }}
          alignItems="center"
          animation={`${rise} 200ms ease-out`}
          bg="$containerBackground"
          border="solid 1px $border"
          borderRadius="12px"
          boxShadow="0 4px 16px $shadow"
          gap="12px"
          pl="16px"
          pr="12px"
          py="14px"
          w={['100%', '400px']}
        >
          <Flex
            color={
              { error: '$error', info: '$info', success: '$success' }[
                toast.tone
              ]
            }
            flexShrink={0}
          >
            <ToastIcon tone={toast.tone} />
          </Flex>
          <Text
            color="$text"
            flex="1"
            minW="0"
            overflowWrap="anywhere"
            typography="body"
            // Some say more on lines of their own.
            whiteSpace="pre-line"
            wordBreak="keep-all"
          >
            {toast.message}
          </Text>
          <Button
            _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
            _hover={{ bg: '$gray100' }}
            alignItems="center"
            aria-label={locale === 'en' ? 'Dismiss' : '알림 닫기'}
            bg="transparent"
            border="none"
            borderRadius="8px"
            boxSize="28px"
            color="$text"
            cursor="pointer"
            display="flex"
            flexShrink={0}
            justifyContent="center"
            onClick={dismissToast}
            p="0"
            type="button"
          >
            <XIcon aria-hidden="true" size={20} />
          </Button>
        </Flex>
      )}
    </Box>
  )
}
