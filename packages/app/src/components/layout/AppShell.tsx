'use client'

import { Box, Flex, VStack } from '@devup-ui/react'
import { usePathname } from 'next/navigation'
import { type ReactNode, useEffect } from 'react'

import { Toaster } from '@/components/common/Toaster'
import { setLocale, useLocale } from '@/lib/locale'
import { activePath, type Menu, visibleTo } from '@/lib/menu'
import { useCurrentUser } from '@/lib/session'

import { Header } from './Header'
import { SessionKeeper } from './SessionKeeper'
import { shellText } from './shell-text'
import { Sidebar } from './Sidebar'
import { TopMenu } from './TopMenu'

/** Header and menu around every signed-in page. */
export function AppShell({
  children,
  menu: fullMenu,
}: {
  children: ReactNode
  menu: Menu
}) {
  const locale = useLocale()
  const pathname = usePathname()
  const user = useCurrentUser()
  // Unknown until the request answers; the server refuses the pages regardless.
  const menu = visibleTo(fullMenu, user?.role !== 'user')
  const active = activePath(fullMenu, pathname)
  const props = { active, locale, menu }

  // The account's choice wins over whatever this browser remembered.
  const savedLocale = user?.locale
  useEffect(() => {
    if (savedLocale) setLocale(savedLocale)
  }, [savedLocale])

  return (
    <VStack h="100dvh">
      <Box
        _focus={{ transform: 'none' }}
        as="a"
        bg="$containerBackground"
        borderRadius="8px"
        boxShadow="0 4px 16px $shadow"
        color="$link"
        href="#content"
        lang={locale}
        left="8px"
        pos="absolute"
        px="16px"
        py="8px"
        top="8px"
        transform="translateY(-200%)"
        typography="body600"
        zIndex={20}
      >
        {shellText(locale).skip}
      </Box>
      <Header {...props} username={user?.name || user?.username} />
      <TopMenu {...props} />
      <Flex flex="1" minH="0">
        <Sidebar {...props} />
        <Box
          as="main"
          bg="$background"
          flex="1"
          id="content"
          minW="0"
          overflow="auto"
          tabIndex={-1}
        >
          {children}
        </Box>
      </Flex>
      <Toaster />
      {user?.idleTimeoutSeconds && (
        <SessionKeeper idleSeconds={user.idleTimeoutSeconds} />
      )}
    </VStack>
  )
}
