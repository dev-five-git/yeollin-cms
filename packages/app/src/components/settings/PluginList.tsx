'use client'

import { Box, css, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import { useWholeMenu } from '@/components/layout/menu-context'
import { PageBody } from '@/components/layout/PageBody'
import { useLocale } from '@/lib/locale'
import { linksBy } from '@/lib/menu'
import { type Plugin, useHiddenMenus } from '@/lib/plugins'

import { pluginText } from './plugin-text'

/** Those that come with the CMS. Others follow by name. */
const ORDER = [
  'dashboard',
  'content',
  'media',
  'search',
  'forms',
  'site',
  'audit-log',
  'redirects',
  'auth',
  'webhooks',
]

const place = ({ name }: Plugin) => {
  const index = ORDER.indexOf(name)
  return index < 0 ? ORDER.length : index
}

/** What this build is made of. Figma: SY-01 (10:19525). */
export function PluginList({ plugins }: { plugins: Plugin[] }) {
  const text = pluginText(useLocale())
  const sorted = [...plugins].sort(
    (a, b) => place(a) - place(b) || a.name.localeCompare(b.name),
  )
  return (
    <PageBody narrow note={text.count(plugins.length)} title={text.title}>
      <VStack as="ul" gap="12px" listStyle="none" m="0" p="0">
        {sorted.map((plugin) => (
          <PluginCard key={plugin.name} plugin={plugin} />
        ))}
      </VStack>
    </PageBody>
  )
}

function PluginCard({ plugin }: { plugin: Plugin }) {
  const locale = useLocale()
  const text = pluginText(locale)
  const hidden = useHiddenMenus().includes(plugin.name)
  const links = linksBy(useWholeMenu(), plugin.name)
  const korean = locale === 'ko'
  const title = (korean && plugin.title_ko) || plugin.title || plugin.name
  const description =
    (korean && plugin.description_ko) || plugin.description || ''

  return (
    <Grid
      as="li"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      columnGap="24px"
      gridTemplateAreas={[
        '"about" "menus" "apis" "settings"',
        '"about settings" "menus apis"',
        null,
        '"about menus apis settings"',
      ]}
      gridTemplateColumns={[
        'minmax(0, 1fr)',
        'minmax(0, 1fr) minmax(0, 1fr)',
        null,
        '360px minmax(0, 1fr) minmax(0, 1fr) auto',
      ]}
      p={['16px', '24px']}
      rowGap="24px"
    >
      <VStack gap="6px" gridArea="about" minW="0">
        <Flex alignItems="center" columnGap="8px" flexWrap="wrap" rowGap="6px">
          <Text as="h2" color="$title" m="0" typography="h3">
            {title}
          </Text>
          <Badge>{`v${plugin.version}`}</Badge>
          {hidden && <Badge>{text.hidden}</Badge>}
        </Flex>
        <Text color="$caption" overflowWrap="anywhere" typography="caption">
          {plugin.name}
        </Text>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {description}
        </Text>
      </VStack>
      <Part area="menus" name={text.menus} none={text.none}>
        {links.map(({ label, path }) => (
          <Tag key={path}>{label[locale]}</Tag>
        ))}
      </Part>
      <Part area="apis" name={text.apis} none={text.none}>
        {plugin.public_apis.map((api) => (
          <Tag key={api} small>
            {api}
          </Tag>
        ))}
      </Part>
      <Box gridArea="settings" justifySelf={['stretch', 'end']}>
        {plugin.settings_page ? (
          <Link
            aria-label={text.settingsOf(title.replace(/ 설정$/, ''))}
            className={css({
              _focusVisible: {
                boxShadow: '0 0 0 2px $primary',
                outline: 'none',
              },
              _hover: { bg: '$gray100' },
              alignItems: 'center',
              bg: '$containerBackground',
              border: 'solid 1px $border',
              borderRadius: '8px',
              color: '$text',
              display: 'flex',
              gap: '8px',
              h: ['48px', '40px'],
              justifyContent: 'center',
              px: '20px',
              textDecoration: 'none',
              typography: 'body600',
              whiteSpace: 'nowrap',
            })}
            href={plugin.settings_page}
          >
            <Flex color="$caption">
              <GearSixIcon aria-hidden="true" size={20} />
            </Flex>
            {text.settings}
          </Link>
        ) : (
          <Text
            as="div"
            color="$caption"
            minW={['0', '97px']}
            textAlign="center"
            typography="body"
          >
            {text.noSettings}
          </Text>
        )}
      </Box>
    </Grid>
  )
}

function Part({
  area,
  children,
  name,
  none,
}: {
  area: 'apis' | 'menus'
  children: ReactNode[]
  name: string
  none: string
}) {
  return (
    <VStack gap="8px" gridArea={area} minW="0">
      <Text as="h3" color="$caption" m="0" typography="caption600">
        {name}
      </Text>
      {children.length > 0 ? (
        <Flex alignItems="flex-start" flexWrap="wrap" gap="6px">
          {children}
        </Flex>
      ) : (
        <Text color="$caption" typography="body">
          {none}
        </Text>
      )}
    </VStack>
  )
}

const Tag = ({ children, small }: { children: string; small?: boolean }) => (
  <Text
    bg="$gray100"
    borderRadius="6px"
    color="$text"
    maxW="100%"
    overflowWrap="anywhere"
    px="10px"
    py="4px"
    typography={small ? 'caption' : 'body'}
  >
    {children}
  </Text>
)
