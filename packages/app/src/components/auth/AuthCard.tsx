'use client'

import { Center, Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import type { Locale } from '@/lib/locale'
import { useBrand } from '@/lib/site'

/** Card that holds the pages in front of the admin. Full screen on mobile. */
export function AuthCard({
  centered = false,
  children,
  dense = false,
  locale,
  width = '440px',
}: {
  /** Center vertically. Otherwise the top edge stays put as content grows. */
  centered?: boolean
  children: ReactNode
  /** Keep the desktop spacing on mobile. */
  dense?: boolean
  locale: Locale
  /** On the desktop. */
  width?: string
}) {
  const brand = useBrand(locale)
  return (
    <VStack
      alignItems="center"
      as="main"
      bg={['$containerBackground', '$background']}
      justifyContent={['flex-start', centered ? 'center' : 'flex-start']}
      lang={locale}
      minH="100dvh"
      pb={['32px', centered ? '48px' : '24px']}
      pt={['64px', centered ? '48px' : 'min(239px, 26.6vh)']}
      px="24px"
    >
      <VStack
        bg="$containerBackground"
        border={['none', 'solid 1px $borderLight']}
        borderRadius={['0', '16px']}
        gap={[dense ? '24px' : '28px', '24px']}
        maxW={['none', width]}
        p={['0', '40px']}
        w="100%"
      >
        <Flex alignItems="center" gap="12px">
          <Center
            aria-hidden="true"
            bg="$primary"
            borderRadius="10px"
            boxSize="40px"
            flexShrink={0}
          >
            <Text color="#FFF" typography="h3">
              {brand.mark}
            </Text>
          </Center>
          <Text color="$title" typography="bodyLg600">
            {brand.title}
          </Text>
        </Flex>
        {children}
      </VStack>
    </VStack>
  )
}
