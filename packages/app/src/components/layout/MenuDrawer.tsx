'use client'

import { Box, Button, Flex, keyframes, Text, VStack } from '@devup-ui/react'
import { ListIcon } from '@phosphor-icons/react/dist/ssr/List'
import { SignOutIcon } from '@phosphor-icons/react/dist/ssr/SignOut'
import { TranslateIcon } from '@phosphor-icons/react/dist/ssr/Translate'
import { UserCircleIcon } from '@phosphor-icons/react/dist/ssr/UserCircle'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { usePathname } from 'next/navigation'
import { type ReactNode, useEffect, useRef, useState } from 'react'

import { useVisit } from '@/lib/leave'
import { type Locale, LOCALES } from '@/lib/locale'
import type { Menu } from '@/lib/menu'
import { DEMO_MODE, signOut, useSwitchLocale } from '@/lib/session'

import { Brand } from './Brand'
import { MenuDivider } from './MenuDivider'
import { MenuList } from './MenuList'
import { shellText } from './shell-text'

const slideIn = keyframes({ from: { transform: 'translateX(-100%)' } })
const slideOut = keyframes({ to: { transform: 'translateX(-100%)' } })
const fadeIn = keyframes({ from: { opacity: 0 } })
const fadeOut = keyframes({ to: { opacity: 0 } })

/** Mobile menu that slides in from the left. Figma: CM-06 (118:44831). */
export function MenuDrawer({
  active,
  locale,
  menu,
  username,
}: {
  active?: string
  locale: Locale
  menu: Menu
  username?: string
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [state, setState] = useState<'closed' | 'closing' | 'open'>('closed')
  const text = shellText(locale)
  const switchLocale = useSwitchLocale()
  const visit = useVisit()
  const shown = state !== 'closed'

  const pathname = usePathname()
  const [page, setPage] = useState(pathname)
  // Also after a question about edits, which the drawer has to wait for.
  if (page !== pathname) {
    setPage(pathname)
    if (state === 'open') setState('closing')
  }

  useEffect(() => {
    if (!shown) return
    const hide = () =>
      setState((current) => (current === 'open' ? 'closing' : current))
    // The drawer owns one history entry, so the back button closes it.
    window.addEventListener('popstate', hide)
    const wide = window.matchMedia('(min-width: 640px)')
    const leave = () => {
      if (wide.matches) window.history.back()
    }
    wide.addEventListener('change', leave)
    return () => {
      window.removeEventListener('popstate', hide)
      wide.removeEventListener('change', leave)
    }
  }, [shown])

  const open = () => {
    dialog.current?.showModal()
    window.history.pushState(window.history.state, '')
    setState('open')
  }
  const dismiss = () => {
    if (state === 'open') window.history.back()
  }

  const row = {
    first: LOCALES.find((option) => option.id !== locale) ?? LOCALES[0],
    name: LOCALES.find((option) => option.id === locale)?.name,
  }

  return (
    <Box display={['block', 'none']}>
      <Button
        _focusVisible={{
          boxShadow: 'inset 0 0 0 2px $primary',
          outline: 'none',
        }}
        alignItems="center"
        aria-expanded={shown}
        aria-haspopup="dialog"
        aria-label={text.openMenu}
        bg="transparent"
        border="none"
        borderRadius="8px"
        boxSize="44px"
        color="$text"
        cursor="pointer"
        display="flex"
        justifyContent="center"
        onClick={open}
        p="0"
        type="button"
      >
        <ListIcon aria-hidden="true" size={20} />
      </Button>
      <Box
        ref={dialog}
        _backdrop={{
          animation:
            state === 'closing'
              ? `${fadeOut} 200ms ease-in forwards`
              : `${fadeIn} 200ms ease-out`,
          bg: '$overlay',
        }}
        _motionReduce={{ animationDuration: '1ms' }}
        animation={
          state === 'closing'
            ? `${slideOut} 200ms ease-in forwards`
            : `${slideIn} 240ms ease-out`
        }
        aria-label={text.menu}
        as="dialog"
        bg="$containerBackground"
        border="none"
        h="100dvh"
        m="0"
        maxH="none"
        maxW="none"
        onAnimationEnd={(event: React.AnimationEvent<HTMLDialogElement>) => {
          if (event.target === event.currentTarget && state === 'closing') {
            dialog.current?.close()
            setState('closed')
          }
        }}
        onCancel={(event: React.SyntheticEvent<HTMLDialogElement>) => {
          event.preventDefault()
          dismiss()
        }}
        onClick={(event: React.MouseEvent<HTMLDialogElement>) => {
          if (event.target === event.currentTarget) dismiss()
        }}
        p="0"
        w="min(300px, 100vw - 44px)"
      >
        <VStack h="100%">
          <Flex
            alignItems="center"
            borderBottom="solid 1px $border"
            flexShrink={0}
            gap="8px"
            h="56px"
            pl="16px"
            pr="4px"
          >
            <Brand locale={locale} />
            <Button
              _focusVisible={{
                boxShadow: 'inset 0 0 0 2px $primary',
                outline: 'none',
              }}
              alignItems="center"
              aria-label={text.closeMenu}
              bg="transparent"
              border="none"
              borderRadius="8px"
              boxSize="44px"
              color="$text"
              cursor="pointer"
              display="flex"
              justifyContent="center"
              onClick={dismiss}
              p="0"
              type="button"
            >
              <XIcon aria-hidden="true" size={20} />
            </Button>
          </Flex>
          <Box
            aria-label={text.menu}
            as="nav"
            flex="1"
            minH="0"
            overflowY="auto"
            p="12px"
          >
            {[menu.main, menu.settings, menu.pinned]
              .filter((sections) => sections.length)
              .map((sections, index) => (
                <Box key={sections[0].id}>
                  {index > 0 && <MenuDivider />}
                  {/* The link takes over the entry the drawer added. */}
                  <MenuList
                    active={active}
                    locale={locale}
                    onNavigate={() => setState('closing')}
                    replace
                    sections={sections}
                  />
                </Box>
              ))}
          </Box>
          <VStack
            borderTop="solid 1px $border"
            flexShrink={0}
            pb="calc(8px + env(safe-area-inset-bottom))"
            pt="8px"
            px="12px"
          >
            <DrawerRow
              icon={<TranslateIcon aria-hidden="true" size={20} />}
              label={`${text.language}: ${row.name}. ${row.first.name}`}
              onClick={() => switchLocale(row.first.id)}
              trailing={row.first.name}
            >
              {text.language} · {row.name}
            </DrawerRow>
            {username && (
              <DrawerRow
                icon={<UserCircleIcon aria-hidden="true" size={20} />}
                onClick={() => {
                  if (visit('/account', { replace: true })) setState('closing')
                }}
              >
                {text.account} · {username}
              </DrawerRow>
            )}
            <DrawerRow
              icon={<SignOutIcon aria-hidden="true" size={20} />}
              onClick={() => void signOut()}
            >
              {DEMO_MODE ? text.reset : text.signOut}
            </DrawerRow>
          </VStack>
        </VStack>
      </Box>
    </Box>
  )
}

function DrawerRow({
  children,
  icon,
  label,
  onClick,
  trailing,
}: {
  children: ReactNode
  icon: ReactNode
  label?: string
  onClick?: () => void
  /** What pressing the row switches to. */
  trailing?: string
}) {
  const content = (
    <>
      <Flex color="$caption" flexShrink={0}>
        {icon}
      </Flex>
      <Text
        overflow="hidden"
        textOverflow="ellipsis"
        typography="body600"
        whiteSpace="nowrap"
      >
        {children}
      </Text>
      {trailing && (
        <Text
          color="$link"
          flexShrink={0}
          ml="auto"
          pl="12px"
          typography="body600"
        >
          {trailing}
        </Text>
      )}
    </>
  )

  if (!onClick) {
    return (
      <Flex alignItems="center" color="$text" gap="6px" h="48px" px="12px">
        {content}
      </Flex>
    )
  }
  return (
    <Button
      _focusVisible={{
        boxShadow: 'inset 0 0 0 2px $primary',
        outline: 'none',
      }}
      _hover={{ bg: '$gray100' }}
      alignItems="center"
      aria-label={label}
      bg="transparent"
      border="none"
      borderRadius="8px"
      color="$text"
      cursor="pointer"
      display="flex"
      gap="6px"
      h="48px"
      onClick={onClick}
      px="12px"
      textAlign="left"
      type="button"
      w="100%"
    >
      {content}
    </Button>
  )
}
