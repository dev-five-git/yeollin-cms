'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowLeftIcon } from '@phosphor-icons/react/dist/ssr/ArrowLeft'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { Button } from '@/components/common/Button'
import { useLocale } from '@/lib/locale'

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

/** Padding, width, and title of an admin page. */
export function PageBody({
  action,
  back,
  badge,
  children,
  narrow = false,
  title,
}: {
  /** Button at the end of the title row. */
  action?: ReactNode
  /** Page this one was opened from, for detail and edit pages. */
  back?: { href: string; label: string }
  /** State of what the page is about, next to its title. */
  badge?: ReactNode
  children: ReactNode
  /** Forms and settings stop at 1040px; lists may use 1440px. */
  narrow?: boolean
  title: string
}) {
  const locale = useLocale()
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
          gap={['4px', '12px']}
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
          {badge}
        </Flex>
        {action}
      </Flex>
      {children}
    </VStack>
  )
}
