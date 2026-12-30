'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import Link from 'next/link'

import { Badge } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'
import { contentText } from '@/components/content/list-words'
import { usePlugins } from '@/components/layout/build-context'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { collectionTitle } from '@/lib/plugins'

import type { SearchResult } from './api'

const LOADING_ROWS = [0, 1, 2]

const card = {
  bg: '$containerBackground',
  border: 'solid 1px $borderLight',
  borderRadius: '12px',
  gap: '6px',
  px: '20px',
  py: '16px',
} as const

/** The text with the words that people look for standing out. */
function Marked({ children, words }: { children: string; words: string[] }) {
  // The longest first, in case one of them begins like another.
  const pattern = words
    .toSorted((a, b) => b.length - a.length)
    .map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
    .join('|')
  // Every second part is what the pattern has caught.
  return children.split(new RegExp(`(${pattern})`, 'giu')).map((part, index) =>
    index % 2 ? (
      <Text
        key={index}
        as="mark"
        bg="transparent"
        color="$link"
        typography="body600"
      >
        {part}
      </Text>
    ) : (
      part
    ),
  )
}

/** What was found, each one with a way to its editor. Figma: 10:38530. */
export function SearchResults({
  languages,
  results,
  timeZone,
  words,
}: {
  /** Of the site, the default one first. */
  languages: string[]
  /** Nothing while they load. */
  results?: SearchResult[]
  timeZone: string
  words: string[]
}) {
  const locale = useLocale()
  const plugins = usePlugins()
  const text = contentText(locale, '')

  const address = ({ collection, id, languages: [found] }: SearchResult) => {
    const path = plugins
      .flatMap(({ collections = [] }) => collections)
      .find(({ name }) => name === collection)?.pagePath
    const query = new URLSearchParams({ edit: id })
    // The editor starts with the default language on its own.
    if (found !== languages[0]) query.set('lang', found)
    return `${path}?${query}`
  }

  return (
    <VStack as="ul" gap={['8px', '12px']} listStyle="none" m="0" p="0">
      {!results &&
        LOADING_ROWS.map((row) => (
          <VStack key={row} {...card} as="li">
            <Skeleton height="24px" width="320px" />
            <Skeleton height="20px" width="560px" />
            <Skeleton height="18px" width="120px" />
          </VStack>
        ))}
      {results?.map((result) => (
        <VStack key={result.id} {...card} as="li" pos="relative">
          <Flex
            alignItems="center"
            flexWrap={['wrap', 'nowrap']}
            gap="8px"
            wordBreak="keep-all"
          >
            <Text
              bg="$gray100"
              borderRadius="6px"
              color="$text"
              flexShrink={0}
              px="10px"
              py="4px"
              typography="caption600"
            >
              {collectionTitle(plugins, result.collection, locale)}
            </Text>
            <Link
              className={css({
                _after: {
                  borderRadius: '12px',
                  content: '""',
                  inset: '0',
                  pos: 'absolute',
                },
                _focusVisible: { outline: 'none' },
                _hover: { textDecoration: 'underline' },
                color: '$link',
                minW: '0',
                overflowWrap: 'anywhere',
                selectors: {
                  '&:focus-visible::after': {
                    boxShadow: '0 0 0 2px $primary',
                  },
                },
                textDecoration: 'none',
                typography: 'body600',
              })}
              href={address(result)}
            >
              {result.title || text.untitled}
            </Link>
            <Badge tone={result.status === 'published' ? 'success' : 'neutral'}>
              {text.statuses[result.status]}
            </Badge>
          </Flex>
          {result.excerpt && (
            <Text
              color="$text"
              overflowWrap="anywhere"
              typography="body"
              wordBreak="keep-all"
            >
              <Marked words={words}>{result.excerpt}</Marked>
            </Text>
          )}
          <Text color="$caption" typography="caption">
            {languages.length > 1 && (
              <Box as="span" textTransform="uppercase">
                {result.languages.join('·')}
                {' · '}
              </Box>
            )}
            {timeAt(result.updatedAt, timeZone).slice(0, 10)}
          </Text>
        </VStack>
      ))}
    </VStack>
  )
}
