'use client'

import { Box, Button, Flex, Text, VStack } from '@devup-ui/react'
import { CaretDownIcon } from '@phosphor-icons/react/dist/ssr/CaretDown'
import { CheckIcon } from '@phosphor-icons/react/dist/ssr/Check'
import { TranslateIcon } from '@phosphor-icons/react/dist/ssr/Translate'
import { type KeyboardEvent, useEffect, useRef, useState } from 'react'

import { type Locale, LOCALES } from '@/lib/locale'
import { useSwitchLocale } from '@/lib/session'

import { shellText } from './shell-text'

const nameOf = (locale: Locale) =>
  LOCALES.find((option) => option.id === locale)?.name

/** Interface language picker in the header. Figma: CM-05 (10:22281). */
export function LanguageMenu({ locale }: { locale: Locale }) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const text = shellText(locale)
  const switchLocale = useSwitchLocale()

  useEffect(() => {
    if (!open) return
    root.current
      ?.querySelector<HTMLElement>('[role=menuitemradio][aria-checked=true]')
      ?.focus()
    const dismiss = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false)
    }
    document.addEventListener('pointerdown', dismiss)
    return () => document.removeEventListener('pointerdown', dismiss)
  }, [open])

  const close = () => {
    setOpen(false)
    trigger.current?.focus()
  }

  const handleKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!open) return
    if (event.key === 'Escape') {
      event.preventDefault()
      close()
    } else if (event.key === 'Tab') {
      setOpen(false)
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      const options = [
        ...(root.current?.querySelectorAll<HTMLElement>(
          '[role=menuitemradio]',
        ) ?? []),
      ]
      const step = event.key === 'ArrowDown' ? 1 : -1
      const index = options.indexOf(document.activeElement as HTMLElement)
      options[(index + step + options.length) % options.length]?.focus()
    }
  }

  return (
    <Box ref={root} onKeyDown={handleKey} pos="relative">
      <Button
        ref={trigger}
        _focusVisible={{
          boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
          outline: 'none',
        }}
        _hover={{ bg: '$gray100' }}
        alignItems="center"
        aria-expanded={open}
        aria-haspopup="menu"
        aria-label={`${text.language}: ${nameOf(locale)}`}
        bg={open ? '$gray100' : 'transparent'}
        border="none"
        borderRadius="8px"
        color="$text"
        cursor="pointer"
        display="flex"
        gap="6px"
        h="36px"
        onClick={() => setOpen((current) => !current)}
        px={['8px', null, '12px']}
        type="button"
      >
        <Flex color={['$text', null, '$caption']}>
          <TranslateIcon aria-hidden="true" size={20} />
        </Flex>
        <Text display={['none', null, 'block']} typography="body600">
          {nameOf(locale)}
        </Text>
        <Flex color="$caption" display={['none', null, 'flex']}>
          <CaretDownIcon aria-hidden="true" size={16} />
        </Flex>
      </Button>
      <VStack
        _motionReduce={{ transition: 'opacity 100ms' }}
        aria-label={text.language}
        bg="$containerBackground"
        border="solid 1px $border"
        borderRadius="12px"
        boxShadow="0 4px 16px $shadow"
        opacity={open ? 1 : 0}
        p="7px"
        pos="absolute"
        right="0"
        role="menu"
        top="calc(100% + 10px)"
        transform={open ? 'none' : 'translateY(-4px)'}
        // Visible at once when opening: a hidden option cannot take focus.
        transition={
          open
            ? 'opacity 150ms ease, transform 150ms ease'
            : 'opacity 150ms ease, transform 150ms ease, visibility 150ms'
        }
        visibility={open ? 'visible' : 'hidden'}
        zIndex={10}
      >
        {LOCALES.map((option) => (
          <LanguageOption
            key={option.id}
            name={option.name}
            onSelect={() => {
              switchLocale(option.id)
              close()
            }}
            selected={option.id === locale}
          />
        ))}
      </VStack>
    </Box>
  )
}

function LanguageOption({
  name,
  onSelect,
  selected,
}: {
  name: string
  onSelect: () => void
  selected: boolean
}) {
  return (
    <Button
      _focusVisible={{
        boxShadow: 'inset 0 0 0 2px $primary',
        outline: 'none',
      }}
      _hover={{ bg: selected ? '$primaryBg' : '$gray100' }}
      alignItems="center"
      aria-checked={selected}
      bg={selected ? '$primaryBg' : 'transparent'}
      border="none"
      borderRadius="8px"
      color={selected ? '$link' : '$text'}
      cursor="pointer"
      display="flex"
      gap="8px"
      h="40px"
      onClick={onSelect}
      px="12px"
      role="menuitemradio"
      tabIndex={-1}
      textAlign="left"
      type="button"
      w="184px"
    >
      <Text flex="1" typography={selected ? 'body600' : 'body'}>
        {name}
      </Text>
      {selected && <CheckIcon aria-hidden="true" size={20} />}
    </Button>
  )
}
