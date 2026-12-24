'use client'

import { Box, Flex, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { usePathname } from 'next/navigation'
import { type ReactNode, useEffect } from 'react'

import { Toaster } from '@/components/common/Toaster'
import { ErrorPage } from '@/components/error/ErrorPage'
import { setLocale, useLocale } from '@/lib/locale'
import {
  activePath,
  isAdminOnly,
  type Menu,
  visibleTo,
  withoutPlugins,
} from '@/lib/menu'
import { useHiddenMenus } from '@/lib/plugins'
import { currentUserQuery } from '@/lib/session'

import { KeepsDeletedProvider } from './build-context'
import { Header } from './Header'
import { MenuProvider } from './menu-context'
import { SessionKeeper } from './SessionKeeper'
import { shellText } from './shell-text'
import { Sidebar } from './Sidebar'
import { TopMenu } from './TopMenu'

/** Header and menu around every signed-in page. */
export function AppShell({
  children,
  keepsDeleted = false,
  menu: fullMenu,
}: {
  children: ReactNode
  /** Whether a plugin brings back what people delete. */
  keepsDeleted?: boolean
  menu: Menu
}) {
  const locale = useLocale()
  const pathname = usePathname()
  const { data: user, isPending } = useQuery(currentUserQuery)
  // Until the role is known, show only what everyone may open.
  const menu = visibleTo(
    withoutPlugins(fullMenu, useHiddenMenus()),
    user ? user.role !== 'user' : !isPending,
  )
  const active = activePath(fullMenu, pathname)
  const props = { active, locale, menu }

  // Wait for the role rather than flash a page the person may not open.
  const guarded = isAdminOnly(fullMenu, pathname)
  const page =
    guarded && user?.role === 'user' ? (
      <ErrorPage kind="forbidden" />
    ) : guarded && isPending ? null : (
      children
    )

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
          <KeepsDeletedProvider value={keepsDeleted}>
            <MenuProvider value={fullMenu}>{page}</MenuProvider>
          </KeepsDeletedProvider>
        </Box>
      </Flex>
      <Toaster />
      {user?.idleTimeoutSeconds && (
        <SessionKeeper idleSeconds={user.idleTimeoutSeconds} />
      )}
    </VStack>
  )
}
