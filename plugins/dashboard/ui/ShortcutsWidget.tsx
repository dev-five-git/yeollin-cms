'use client'

import { css, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowSquareOutIcon } from '@phosphor-icons/react/dist/ssr/ArrowSquareOut'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'
import { ChartBarIcon } from '@phosphor-icons/react/dist/ssr/ChartBar'
import { LinkSimpleIcon } from '@phosphor-icons/react/dist/ssr/LinkSimple'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import Link from 'next/link'

import type { Locale } from '@/lib/locale'

import { isOutside, type ShownShortcut } from './api'
import type { DashboardText } from './dashboard-text'

/** Outside tools that people recognize by their icon. */
const TOOLS = [
  { host: 'analytics.google.com', icon: ChartBarIcon },
  { host: 'search.google.com', icon: MagnifyingGlassIcon },
]

function ShortcutIcon({ address }: { address: string }) {
  const Icon =
    TOOLS.find(({ host }) => address.startsWith(`https://${host}/`))?.icon ??
    LinkSimpleIcon
  return <Icon aria-hidden="true" size={20} />
}

/** Links that an administrator put on the dashboard. */
export function ShortcutsWidget({
  editable,
  locale,
  shortcuts,
  text,
}: {
  editable: boolean
  locale: Locale
  shortcuts: ShownShortcut[]
  text: DashboardText
}) {
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      gridColumn="1 / -1"
      minW="0"
      p={['16px', '24px']}
    >
      <Flex alignItems="center" gap="8px">
        <Text as="h2" color="$caption" flex="1" m="0" typography="body">
          {text.shortcuts}
        </Text>
        {editable && (
          <Link
            aria-label={`${text.shortcuts} ${text.edit}`}
            className={css({
              _focusVisible: {
                boxShadow: '0 0 0 2px $primary',
                outline: 'none',
              },
              _hover: { color: '$text' },
              alignItems: 'center',
              borderRadius: '4px',
              color: '$caption',
              display: 'flex',
              gap: '2px',
              minH: '24px',
              textDecoration: 'none',
              typography: 'caption600',
            })}
            href="/dashboard/settings"
          >
            {text.edit}
            <CaretRightIcon aria-hidden="true" size={16} />
          </Link>
        )}
      </Flex>
      <Grid
        as="ul"
        gap={['8px', '12px']}
        gridTemplateColumns={[
          'repeat(2, minmax(0, 1fr))',
          null,
          'repeat(4, minmax(0, 1fr))',
        ]}
        listStyle="none"
        m="0"
        p="0"
      >
        {shortcuts.map((shortcut) => {
          const outside = isOutside(shortcut.address)
          return (
            <Flex key={shortcut.id} as="li">
              <Link
                className={css({
                  _focusVisible: {
                    boxShadow: '0 0 0 2px $primary',
                    outline: 'none',
                  },
                  _hover: { bg: '$gray200' },
                  alignItems: 'center',
                  bg: '$gray100',
                  borderRadius: '8px',
                  color: '$title',
                  display: 'flex',
                  gap: '8px',
                  minW: '0',
                  px: '16px',
                  py: '14px',
                  textDecoration: 'none',
                  transition: 'background-color 160ms ease-out',
                  w: '100%',
                })}
                href={shortcut.address}
                {...(outside && { rel: 'noreferrer', target: '_blank' })}
              >
                <Flex color="$caption" flexShrink={0}>
                  <ShortcutIcon address={shortcut.address} />
                </Flex>
                <Text
                  flex="1"
                  minW="0"
                  overflowWrap="anywhere"
                  typography="body600"
                  wordBreak="keep-all"
                >
                  {shortcut.name[locale]}
                </Text>
                <Flex color="$caption" flexShrink={0}>
                  {outside ? (
                    <ArrowSquareOutIcon aria-label={text.outside} size={16} />
                  ) : (
                    <CaretRightIcon aria-hidden="true" size={16} />
                  )}
                </Flex>
              </Link>
            </Flex>
          )
        })}
      </Grid>
    </VStack>
  )
}
