import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { InfoIcon } from '@phosphor-icons/react/dist/ssr/Info'
import { WarningIcon } from '@phosphor-icons/react/dist/ssr/Warning'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import type { ReactNode } from 'react'

import { WholeDays } from './WholeDays'

export interface AlertProps {
  description?: string
  /** Goes on after the description, for words that stand out. */
  more?: ReactNode
  title: string
  tone: 'error' | 'info' | 'success' | 'warning'
}

const ICONS = {
  error: WarningCircleIcon,
  info: InfoIcon,
  success: CheckCircleIcon,
  warning: WarningIcon,
}

/** Figma: 02_Components / Alert (10:4357). Errors interrupt; other tones wait. */
export function Alert({ description, more, title, tone }: AlertProps) {
  const Icon = ICONS[tone]
  return (
    <Flex
      bg={
        {
          error: '$errorBg',
          info: '$infoBg',
          success: '$successBg',
          warning: '$warningBg',
        }[tone]
      }
      borderRadius="8px"
      gap="12px"
      px="16px"
      py="12px"
      role={tone === 'error' ? 'alert' : 'status'}
    >
      <Box
        aria-hidden="true"
        boxSize="20px"
        color={
          {
            error: '$error',
            info: '$info',
            success: '$success',
            warning: '$warning',
          }[tone]
        }
        flexShrink={0}
      >
        <Icon size={20} />
      </Box>
      <VStack flex="1" gap="2px" minW="0">
        <Text color="$title" typography="body600" wordBreak="keep-all">
          <WholeDays>{title}</WholeDays>
        </Text>
        {description && (
          <Text
            color="$text"
            typography="body"
            whiteSpace="pre-line"
            wordBreak="keep-all"
          >
            <WholeDays>{description}</WholeDays>
            {more}
          </Text>
        )}
      </VStack>
    </Flex>
  )
}
