import { Center, Flex, Text, VStack } from '@devup-ui/react'
import type { Metadata } from 'next'

import { SignInForm } from '@/components/auth/SignInForm'

export const metadata: Metadata = { title: '로그인 - Yeollin CMS' }

/** Figma: CM-01 (10:20759). */
export default function SignInPage() {
  return (
    <VStack
      alignItems="center"
      as="main"
      bg={['$containerBackground', '$background']}
      lang="ko"
      minH="100dvh"
      pb={['32px', '24px']}
      pt={['64px', 'min(239px, 26.6vh)']}
      px="24px"
    >
      <VStack
        bg="$containerBackground"
        border={['none', 'solid 1px $borderLight']}
        borderRadius={['0', '16px']}
        gap={['28px', '24px']}
        maxW={['none', '440px']}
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
              Y
            </Text>
          </Center>
          <Text color="$title" typography="bodyLg600">
            Yeollin CMS 관리자
          </Text>
        </Flex>
        <Text as="h1" color="$title" m="0" typography="h1">
          로그인
        </Text>
        <SignInForm />
      </VStack>
    </VStack>
  )
}
