import { Box, VStack } from '@devup-ui/react'

import type { Locale } from '@/lib/locale'
import type { Menu } from '@/lib/menu'

import { MenuDivider } from './MenuDivider'
import { MenuList } from './MenuList'
import { shellText } from './shell-text'

/** Figma: 02_Components / Sidebar (10:4641). Shown from 1024px. */
export function Sidebar({
  active,
  locale,
  menu,
}: {
  active?: string
  locale: Locale
  menu: Menu
}) {
  const props = { active, locale }
  return (
    <VStack
      aria-label={shellText(locale).menu}
      as="nav"
      bg="$containerBackground"
      borderRight="solid 1px $border"
      display={['none', null, 'flex']}
      flexShrink={0}
      lang={locale}
      w="240px"
    >
      <Box flex="1" minH="0" overflowY="auto" p="12px">
        <MenuList {...props} sections={menu.main} />
        {menu.settings.length > 0 && (
          <>
            <MenuDivider />
            <MenuList {...props} sections={menu.settings} />
          </>
        )}
      </Box>
      {menu.pinned.length > 0 && (
        <Box borderTop="solid 1px $border" flexShrink={0} mx="12px" py="8px">
          <MenuList {...props} sections={menu.pinned} />
        </Box>
      )}
    </VStack>
  )
}
