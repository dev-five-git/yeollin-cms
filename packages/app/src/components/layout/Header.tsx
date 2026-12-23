'use client'

import { Box, Button, css, Flex, Text } from '@devup-ui/react'
import { SignOutIcon } from '@phosphor-icons/react/dist/ssr/SignOut'
import { UserCircleIcon } from '@phosphor-icons/react/dist/ssr/UserCircle'
import Link from 'next/link'

import type { Locale } from '@/lib/locale'
import type { Menu } from '@/lib/menu'
import { DEMO_MODE, signOut } from '@/lib/session'

import { Brand } from './Brand'
import { LanguageMenu } from './LanguageMenu'
import { MenuDrawer } from './MenuDrawer'
import { shellText } from './shell-text'

/** Figma: 02_Components / Header (10:4613), CM-05 (10:22279). */
export function Header({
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
  const text = shellText(locale)
  const signOutLabel = DEMO_MODE ? text.reset : text.signOut

  return (
    <Flex
      alignItems="center"
      as="header"
      bg="$containerBackground"
      borderBottom={['solid 1px $border', null, 'solid 1px $border']}
      flexShrink={0}
      gap={['4px', '12px', '16px']}
      h={['56px', null, '64px']}
      lang={locale}
      pl={['4px', '16px', '24px']}
      pr={['16px', null, '24px']}
    >
      <MenuDrawer
        active={active}
        locale={locale}
        menu={menu}
        username={username}
      />
      <Brand locale={locale} />
      {DEMO_MODE && (
        <Text
          bg="$primaryBg"
          borderRadius="12px"
          color="$link"
          display={['none', null, 'block']}
          px="10px"
          py="3px"
          typography="caption600"
          whiteSpace="nowrap"
        >
          {text.demo}
        </Text>
      )}
      <Flex alignItems="center" display={['none', 'flex']} gap="4px">
        <LanguageMenu locale={locale} />
        <Link
          aria-label={`${text.account}${username ? `: ${username}` : ''}`}
          className={css({
            _focusVisible: {
              boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
              outline: 'none',
            },
            _hover: { bg: '$gray100' },
            alignItems: 'center',
            borderRadius: '8px',
            color: '$text',
            display: 'flex',
            gap: '6px',
            h: '36px',
            maxW: '200px',
            px: ['8px', null, '12px'],
            textDecoration: 'none',
          })}
          href="/account"
        >
          <Flex color={['$text', null, '$caption']} flexShrink={0}>
            <UserCircleIcon aria-hidden="true" size={20} />
          </Flex>
          <Text
            display={['none', null, 'block']}
            overflow="hidden"
            textOverflow="ellipsis"
            typography="body600"
            whiteSpace="nowrap"
          >
            {username ?? text.account}
          </Text>
        </Link>
        <Button
          _focusVisible={{
            boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
            outline: 'none',
          }}
          _hover={{ bg: '$gray100' }}
          alignItems="center"
          aria-label={signOutLabel}
          bg="transparent"
          border="none"
          borderRadius="8px"
          color="$text"
          cursor="pointer"
          display="flex"
          gap="6px"
          h="36px"
          onClick={() => void signOut()}
          px={['8px', null, '12px']}
          type="button"
        >
          <Flex color={['$text', null, '$caption']}>
            <SignOutIcon aria-hidden="true" size={20} />
          </Flex>
          <Box
            as="span"
            display={['none', null, 'inline']}
            typography="body600"
            whiteSpace="nowrap"
          >
            {signOutLabel}
          </Box>
        </Button>
      </Flex>
    </Flex>
  )
}
