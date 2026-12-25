'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery } from '@tanstack/react-query'
import { Suspense, useEffect } from 'react'

import { Button } from '@/components/common/Button'
import { contentText } from '@/components/content/list-words'
import { usePlugins } from '@/components/layout/build-context'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { nativeName } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'

import { longEnough, PAGE_SIZE, searchQuery } from './api'
import { searchText } from './search-text'
import { SearchMessage } from './SearchMessage'
import { SearchResults } from './SearchResults'
import { useConditions } from './use-conditions'

/** Finds content by what is written in it. Figma: CT-15 (10:38528). */
export function Search() {
  return (
    // The conditions in the address are only known in the browser.
    <Suspense>
      <Finder />
    </Suspense>
  )
}

function Finder() {
  const locale = useLocale()
  const text = searchText(locale)
  const words = listText(locale)
  const { allStatuses } = text
  const { statuses } = contentText(locale, '')
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const site = useQuery(siteLanguagesQuery)
  const languages = site.data ?? []
  const { change, conditions } = useConditions()
  const { q, status } = conditions
  // Someone may have removed the language since the address was made.
  const language = languages.includes(conditions.language)
    ? conditions.language
    : ''
  const page = conditions.page

  const isAdmin = useCurrentUser()?.role !== 'user'
  const collections = usePlugins()
    .flatMap(({ collections: all = [] }) => all)
    .filter(
      ({ adminOnly, searched }) =>
        searched !== false && (isAdmin || !adminOnly),
    )
  const names = collections.map(
    ({ label, labelKo }) => (locale === 'ko' && labelKo) || label,
  )
  const ready = longEnough(q) && names.length > 0
  const { data, error, isPlaceholderData, refetch } = useQuery({
    ...searchQuery({ ...conditions, language }),
    enabled: ready && !site.isPending,
  })
  const total = data?.total ?? 0
  const filtered = Boolean(status || language)

  // The last page may be gone after deleting.
  const lastPage = Math.max(1, Math.ceil(total / PAGE_SIZE))
  const outside = ready && data && !isPlaceholderData && page > lastPage
  useEffect(() => {
    if (outside) change({ page: lastPage })
  })

  const several = languages.length > 1
  const glass = <MagnifyingGlassIcon size={24} />
  return (
    <PageBody title={text.title}>
      <VStack gap="16px">
        {names.length > 0 && (
          <ListTools
            filters={[
              {
                id: 'status',
                label: text.status,
                options: [
                  { label: allStatuses, value: '' },
                  { label: statuses.published, value: 'published' },
                  { label: statuses.draft, value: 'draft' },
                ],
                value: status,
              },
              ...(several
                ? [
                    {
                      id: 'language',
                      label: text.language,
                      options: [
                        { label: text.allLanguages, value: '' },
                        ...languages.map((code) => ({
                          label: nativeName(code),
                          value: code,
                        })),
                      ],
                      value: language,
                    },
                  ]
                : []),
            ]}
            forSearch
            onChange={change}
            onSearch={(search) => change({ q: search })}
            placeholder={text.search}
            search={q}
          />
        )}
        {!ready ? (
          names.length === 0 ? (
            <SearchMessage icon={glass} title={text.noContent} />
          ) : (
            <SearchMessage
              icon={glass}
              note={text.scope(names)}
              title={q ? text.moreLetters : text.start}
            />
          )
        ) : error && !data ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={words.failed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => void refetch()}
                variant="secondary"
              >
                {words.retry}
              </Button>
            </ListMessage>
          </Box>
        ) : data && total === 0 ? (
          <SearchMessage
            icon={glass}
            note={
              filtered ? text.checkWordsAndFilters(several) : text.checkWords
            }
            title={text.none(data.q)}
          >
            {filtered && (
              <Button
                icon={
                  <Flex color="$caption">
                    <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                  </Flex>
                }
                onClick={() => change({ language: '', status: '' })}
                variant="secondary"
              >
                {words.clear}
              </Button>
            )}
          </SearchMessage>
        ) : (
          <>
            {data && (
              <Text
                aria-live="polite"
                as="h2"
                color="$title"
                m="0"
                overflowWrap="anywhere"
                typography="body600"
              >
                {text.found(data.q, total)}
              </Text>
            )}
            <Box
              aria-busy={!data || isPlaceholderData}
              aria-label={data ? undefined : words.loading}
              opacity={isPlaceholderData ? 0.6 : 1}
            >
              <SearchResults
                languages={languages}
                results={data?.results}
                timeZone={timeZone}
                words={(data?.q ?? q).split(/\s+/).filter(Boolean)}
              />
            </Box>
            {data && (
              <>
                <Text
                  color="$caption"
                  display={['block', 'none']}
                  typography="caption"
                >
                  {words.total(total)}
                </Text>
                <ListPages
                  onChange={(next) => change({ page: next })}
                  page={page}
                  pageSize={PAGE_SIZE}
                  total={total}
                />
              </>
            )}
          </>
        )}
      </VStack>
    </PageBody>
  )
}
