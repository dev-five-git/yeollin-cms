'use client'

import { css, Flex, Text, VStack } from '@devup-ui/react'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'
import { useQuery } from '@tanstack/react-query'
import Link from 'next/link'
import { useId } from 'react'

import { Skeleton } from '@/components/common/Skeleton'
import type { Locale } from '@/lib/locale'

import { numberQuery, type WidgetSummary } from './api'
import { type DashboardText, unitFor } from './dashboard-text'
import { WidgetFailure } from './WidgetFailure'

/** A number that leads to the list behind it. */
export function NumberWidget({
  locale,
  text,
  widget,
}: {
  locale: Locale
  text: DashboardText
  widget: WidgetSummary
}) {
  const id = useId()
  const query = useQuery(numberQuery(widget.id))
  const { isError, refetch } = query
  const data = query.data?.number
  const title = widget.title[locale]

  if (isError && !data) {
    return (
      <VStack
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        gap="16px"
        p={['16px', '24px']}
      >
        <Text color="$caption" typography="body" wordBreak="keep-all">
          {title}
        </Text>
        <WidgetFailure
          onRetry={() => void refetch()}
          text={text}
          title={title}
        />
      </VStack>
    )
  }

  return (
    <Link
      // The title names the link; the number and its unit describe it.
      aria-describedby={`${id}-value ${id}-note`}
      aria-labelledby={`${id}-title`}
      className={css({
        _focusVisible: {
          boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
          outline: 'none',
        },
        _hover: { borderColor: '$caption' },
        bg: '$containerBackground',
        border: 'solid 1px $borderLight',
        borderRadius: '12px',
        display: 'flex',
        flexDirection: 'column',
        gap: '4px',
        minW: '0',
        p: ['16px', '24px'],
        textDecoration: 'none',
        transition: 'border-color 160ms ease-out',
      })}
      href={widget.path ?? '/'}
    >
      <Flex alignItems="flex-start" gap="4px">
        <Text
          color="$caption"
          flex="1"
          id={`${id}-title`}
          typography="body"
          wordBreak="keep-all"
        >
          {title}
        </Text>
        <Flex
          aria-hidden="true"
          color="$caption"
          display={['flex', 'none']}
          mt="3px"
        >
          <CaretRightIcon size={16} />
        </Flex>
      </Flex>
      <Flex alignItems="baseline" gap="4px" id={`${id}-value`} minH="39px">
        {data ? (
          <>
            <Text color="$title" typography="display">
              {data.value.toLocaleString(locale)}
            </Text>
            <Text color="$caption" typography="body">
              {unitFor(data.value, data.unit[locale], locale)}
            </Text>
          </>
        ) : (
          <Flex alignSelf="center">
            <Skeleton height="28px" width="72px" />
          </Flex>
        )}
      </Flex>
      <Flex
        alignItems="center"
        gap="8px"
        minH={['20px', '36px']}
        mt="auto"
        pt={['0', '16px']}
      >
        <Text
          color="$caption"
          flex="1"
          id={`${id}-note`}
          typography="caption"
          wordBreak="keep-all"
        >
          {data?.note?.[locale]}
        </Text>
        <Flex
          alignItems="center"
          aria-hidden="true"
          color="$caption"
          display={['none', 'flex']}
          flexShrink={0}
          gap="2px"
        >
          <Text typography="caption600">{text.all}</Text>
          <CaretRightIcon size={16} />
        </Flex>
      </Flex>
    </Link>
  )
}
