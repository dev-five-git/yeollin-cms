'use client'

import { Box, Button, Flex, keyframes, Text } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { InfoIcon } from '@phosphor-icons/react/dist/ssr/Info'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { XCircleIcon } from '@phosphor-icons/react/dist/ssr/XCircle'
import { useEffect, useRef } from 'react'

import { useLocale } from '@/lib/locale'
import { dismissToast, type ToastMessage, useToast } from '@/lib/toast'

const ICONS = {
  error: XCircleIcon,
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

/** Pages with a bar at the bottom read it, so that they can scroll out from behind both. */
const TOAST_ROOM = '--toast-room'

/** Shows the latest toast. Figma: 02_Components / Toast (10:4331). */
export function ToastArea({ inDialog = false }: { inDialog?: boolean }) {
  const toast = useToast(inDialog)
  const locale = useLocale()
  const area = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (inDialog || !toast || !area.current) return
    const { style } = document.documentElement
    style.setProperty(TOAST_ROOM, `${area.current.offsetHeight + 16}px`)
    return () => {
      style.removeProperty(TOAST_ROOM)
    }
  }, [inDialog, toast])

  return (
    // Always present, so screen readers announce what appears inside it.
    <Box
      ref={area}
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
            // Fingers need more room than the 28px that show.
            _before={{ content: '""', inset: '-8px', pos: 'absolute' }}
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
            pos="relative"
            type="button"
          >
            <XIcon aria-hidden="true" size={20} />
          </Button>
        </Flex>
      )}
    </Box>
  )
}
