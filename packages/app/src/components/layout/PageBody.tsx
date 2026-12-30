'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowLeftIcon } from '@phosphor-icons/react/dist/ssr/ArrowLeft'
import Link from 'next/link'
import { type ReactNode, useEffect, useRef } from 'react'

import { TintedGround } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { useLocale } from '@/lib/locale'
import { usePageTitle } from '@/lib/page-title'

/** Secondary button for the title row. Only its icon fits on mobile. */
export function PageAction({
  icon,
  label,
  onClick,
}: {
  icon: ReactNode
  label: string
  onClick: () => void
}) {
  return (
    <Box
      flexShrink={0}
      selectors={{
        '& > button': { px: ['13px', '20px'] },
        '& > button > span': { display: ['none', 'inline'] },
      }}
    >
      <Button
        aria-label={label}
        icon={<Flex color={['$text', '$caption']}>{icon}</Flex>}
        onClick={onClick}
        variant="secondary"
      >
        <span>{label}</span>
      </Button>
    </Box>
  )
}

/** Only on mobile, in place of the title row. */
function BackToList({ onBack, title }: { onBack: () => void; title: string }) {
  const locale = useLocale()
  const row = useRef<HTMLDivElement>(null)
  // What was focused is hidden now.
  useEffect(() => row.current?.querySelector('button')?.focus(), [])
  return (
    <Flex ref={row} alignItems="center" display={['flex', 'none']} gap="4px">
      <IconButton
        aria-label={locale === 'en' ? `Back to ${title}` : `${title} 목록으로`}
        onClick={onBack}
      >
        <ArrowLeftIcon aria-hidden="true" size={20} />
      </IconButton>
      <Text color="$caption" typography="body600">
        {title}
      </Text>
    </Flex>
  )
}

/** Padding, width, and title of an admin page. */
export function PageBody({
  action,
  back,
  badge,
  children,
  item,
  narrow = false,
  note,
  tab,
  title,
}: {
  /** Button at the end of the title row. */
  action?: ReactNode
  /** Page this one was opened from, for detail and edit pages. */
  back?: { href: string; label: string }
  /** State of what the page is about, next to its title. */
  badge?: ReactNode
  children: ReactNode
  /** On mobile the page shows one of its items, with a way back to the rest. */
  item?: { onBack: () => void }
  /** Forms and settings stop at 1040px; lists may use 1440px. */
  narrow?: boolean
  /** What people should know before they use the page. */
  note?: string
  /** Part of the page that is open, for the title of the browser. */
  tab?: string
  title: string
}) {
  const locale = useLocale()
  usePageTitle(tab ? `${tab} - ${title}` : title)
  return (
    <VStack
      gap={['16px', '24px']}
      lang={locale}
      maxW={narrow ? '1040px' : '1440px'}
      pb={['32px', '48px']}
      pt={['20px', '32px']}
      px={['16px', '24px', '40px']}
      w="100%"
    >
      {item && <BackToList onBack={item.onBack} title={title} />}
      <VStack display={[item ? 'none' : 'flex', 'flex']} gap="4px">
        <Flex alignItems="center" gap={['8px', '16px']}>
          {back && (
            <Link
              aria-label={back.label}
              className={css({
                _focusVisible: {
                  boxShadow: '0 0 0 2px $primary',
                  outline: 'none',
                },
                _hover: { bg: '$gray200' },
                alignItems: 'center',
                borderRadius: '8px',
                boxSize: ['44px', '36px'],
                color: '$text',
                display: 'flex',
                flexShrink: 0,
                justifyContent: 'center',
              })}
              href={back.href}
            >
              <ArrowLeftIcon aria-hidden="true" size={20} />
            </Link>
          )}
          <Flex
            alignItems={['flex-start', 'center']}
            flex="1"
            flexDirection={['column', 'row']}
            gap={['6px', '12px']}
            minW="0"
          >
            <Text
              as="h1"
              color="$title"
              fontSize={[back ? '18px' : '20px', '24px']}
              m="0"
              overflowWrap="anywhere"
              typography="h1"
            >
              {title}
            </Text>
            {badge && <TintedGround>{badge}</TintedGround>}
          </Flex>
          {action}
        </Flex>
        {note && (
          <Text color="$caption" typography="bodySm" wordBreak="keep-all">
            {note}
          </Text>
        )}
      </VStack>
      {children}
    </VStack>
  )
}
