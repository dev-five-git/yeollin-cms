'use client'

import { css, Flex } from '@devup-ui/react'
import Link from 'next/link'
import { useEffect, useRef } from 'react'

import type { Locale } from '@/lib/locale'
import type { Menu } from '@/lib/menu'

import { shellText } from './shell-text'

/** Scrolling menu for 640 to 1023px. Figma: CM-06 (10:22587). */
export function TopMenu({
  active,
  locale,
  menu,
}: {
  active?: string
  locale: Locale
  menu: Menu
}) {
  const list = useRef<HTMLDivElement>(null)
  const links = [...menu.main, ...menu.settings, ...menu.pinned].flatMap(
    (section) => section.links,
  )

  useEffect(() => {
    const row = list.current
    const current = row?.querySelector<HTMLElement>('[aria-current=page]')
    if (!row || !current) return
    const center = () => {
      // Moves only this row; scrollIntoView could also scroll the page.
      row.scrollLeft =
        current.offsetLeft - (row.clientWidth - current.offsetWidth) / 2
    }
    // Also tells the first size, and that the row shows again.
    const sizes = new ResizeObserver(center)
    sizes.observe(row)
    return () => sizes.disconnect()
    // Links that need a role arrive later, the current one possibly among them.
  }, [active, links.length])

  return (
    <Flex
      ref={list}
      aria-label={shellText(locale).menu}
      as="nav"
      bg="$containerBackground"
      borderBottom="solid 1px $border"
      display={['none', 'flex', 'none']}
      flexShrink={0}
      gap="8px"
      lang={locale}
      overflowX="auto"
      pos="relative"
      px="16px"
      py="8px"
    >
      {links.map((link) => {
        const selected = link.path === active
        return (
          <Link
            key={link.path}
            aria-current={selected ? 'page' : undefined}
            className={css({
              _focusVisible: {
                boxShadow: 'inset 0 0 0 2px $primary',
                outline: 'none',
              },
              _hover: { bg: selected ? '$primaryBg' : '$gray100' },
              bg: selected ? '$primaryBg' : 'transparent',
              borderRadius: '8px',
              color: selected ? '$link' : '$text',
              flexShrink: 0,
              px: '14px',
              py: '8px',
              textDecoration: 'none',
              typography: selected ? 'body600' : 'body',
              whiteSpace: 'nowrap',
            })}
            href={link.path}
          >
            {link.label[locale]}
          </Link>
        )
      })}
    </Flex>
  )
}
