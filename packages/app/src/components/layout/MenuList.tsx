'use client'

import { Box, Button, css, Flex, Text, VStack } from '@devup-ui/react'
import { CaretDownIcon } from '@phosphor-icons/react/dist/ssr/CaretDown'
import Link from 'next/link'
import { useId, useState } from 'react'

import type { Locale } from '@/lib/locale'
import type { MenuSection } from '@/lib/menu'

import { MenuIcon } from './MenuIcon'

interface MenuListProps {
  /** Path of the link that represents the current page. */
  active?: string
  /** Called after a link is chosen, so an overlay can close itself. */
  onNavigate?: () => void
  /** Replace the history entry instead of adding one. */
  replace?: boolean
  locale: Locale
  sections: MenuSection[]
}

/** Figma: 02_Components / NavItem (10:4299). Rows are 48px tall on mobile. */
export function MenuList({ sections, ...props }: MenuListProps) {
  const current = sections.find((section) =>
    section.links.some((link) => link.path === props.active),
  )?.id
  // The section of the current page is open until another one is chosen there.
  const [choice, setChoice] = useState<{ at?: string; open?: string }>({})
  const open = choice.at === current ? choice.open : current

  return (
    <VStack as="ul" gap="2px" listStyle="none" m="0" p="0">
      {sections.map((section) => (
        <Box key={section.id} as="li">
          {section.single ? (
            <MenuLinkRow
              {...props}
              icon={section.icon}
              label={section.label[props.locale]}
              path={section.links[0].path}
            />
          ) : (
            <MenuGroupRow
              {...props}
              onToggle={() =>
                setChoice({
                  at: current,
                  open: open === section.id ? undefined : section.id,
                })
              }
              open={open === section.id}
              section={section}
            />
          )}
        </Box>
      ))}
    </VStack>
  )
}

function MenuGroupRow({
  onToggle,
  open,
  section,
  ...props
}: Omit<MenuListProps, 'sections'> & {
  onToggle: () => void
  open: boolean
  section: MenuSection
}) {
  const id = useId()
  return (
    <>
      <Button
        _focusVisible={{
          boxShadow: 'inset 0 0 0 2px $primary',
          outline: 'none',
        }}
        _hover={{ bg: '$gray100' }}
        alignItems="center"
        aria-controls={id}
        aria-expanded={open}
        bg="transparent"
        border="none"
        borderRadius="8px"
        color="$text"
        cursor="pointer"
        display="flex"
        gap="12px"
        h={['48px', '40px']}
        onClick={onToggle}
        px="12px"
        textAlign="left"
        type="button"
        w="100%"
      >
        <Flex color="$caption" flexShrink={0}>
          <MenuIcon name={section.icon} />
        </Flex>
        <Text
          flex="1"
          overflow="hidden"
          textOverflow="ellipsis"
          title={section.label[props.locale]}
          typography="body600"
          whiteSpace="nowrap"
        >
          {section.label[props.locale]}
        </Text>
        <Flex
          _motionReduce={{ transition: 'none' }}
          color="$caption"
          flexShrink={0}
          transform={open ? 'rotate(180deg)' : 'none'}
          transition="transform 200ms ease"
        >
          <CaretDownIcon aria-hidden="true" size={16} />
        </Flex>
      </Button>
      <Box
        _motionReduce={{ transition: 'none' }}
        display="grid"
        gridTemplateRows={open ? '1fr' : '0fr'}
        id={id}
        transition="grid-template-rows 200ms ease, visibility 200ms"
        visibility={open ? 'visible' : 'hidden'}
      >
        <VStack
          as="ul"
          gap="2px"
          listStyle="none"
          m="0"
          minH="0"
          overflow="hidden"
          p="0"
        >
          {section.links.map((link, index) => (
            <Box key={link.path} as="li" pt={index === 0 ? '2px' : '0'}>
              {link.separated && index > 0 && (
                <Box
                  bg="$borderLight"
                  h="1px"
                  mb="8px"
                  ml="44px"
                  mr="12px"
                  mt="6px"
                />
              )}
              <MenuLinkRow
                {...props}
                label={link.label[props.locale]}
                path={link.path}
              />
            </Box>
          ))}
        </VStack>
      </Box>
    </>
  )
}

function MenuLinkRow({
  active,
  icon,
  label,
  onNavigate,
  path,
  replace,
}: Omit<MenuListProps, 'locale' | 'sections'> & {
  icon?: MenuSection['icon']
  label: string
  path: string
}) {
  const selected = active === path
  return (
    <Link
      aria-current={selected ? 'page' : undefined}
      className={css({
        _focusVisible: {
          boxShadow: 'inset 0 0 0 2px $primary',
          outline: 'none',
        },
        _hover: { bg: selected ? '$primaryBg' : '$gray100' },
        alignItems: 'center',
        bg: selected ? '$primaryBg' : 'transparent',
        borderRadius: '8px',
        color: selected ? '$link' : '$text',
        display: 'flex',
        gap: '12px',
        h: ['48px', '40px'],
        pl: icon ? '12px' : '44px',
        pr: '12px',
        textDecoration: 'none',
      })}
      href={path}
      onClick={onNavigate}
      replace={replace}
    >
      {icon && (
        <Flex color={selected ? '$link' : '$caption'} flexShrink={0}>
          <MenuIcon name={icon} />
        </Flex>
      )}
      <Text
        flex="1"
        overflow="hidden"
        textOverflow="ellipsis"
        title={label}
        typography={icon || selected ? 'body600' : 'body'}
        whiteSpace="nowrap"
      >
        {label}
      </Text>
    </Link>
  )
}
