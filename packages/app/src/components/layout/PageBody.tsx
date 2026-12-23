'use client'

import { Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { useLocale } from '@/lib/locale'

/** Padding, width, and title of an admin page. */
export function PageBody({
  children,
  narrow = false,
  title,
}: {
  children: ReactNode
  /** Forms and settings stop at 1040px; lists may use 1440px. */
  narrow?: boolean
  title: string
}) {
  const locale = useLocale()
  return (
    <VStack
      gap={['16px', '24px']}
      lang={locale}
      maxW={narrow ? '1040px' : '1440px'}
      pb={['32px', '48px']}
      pt={['20px', '32px']}
      px={['16px', '24px', '40px']}
      w="100%"
    >
      <Text
        as="h1"
        color="$title"
        fontSize={['20px', '24px']}
        m="0"
        typography="h1"
      >
        {title}
      </Text>
      {children}
    </VStack>
  )
}
