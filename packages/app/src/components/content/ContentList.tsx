'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQueries, useQuery } from '@tanstack/react-query'
import Link from 'next/link'
import { useRouter } from 'next/navigation'
import { useCallback, useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { SelectionBar } from '@/components/list/SelectionBar'
import {
  type ContentEntry,
  contentPageQuery,
  ContentRequestError,
  type ListQuery,
  loadPage,
  useMutate,
} from '@/lib/content'
import {
  accountName,
  accountNameQuery,
  languageName,
  nativeName,
} from '@/lib/content-edit'
import { downloadExcel } from '@/lib/excel'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { ConfirmEntries } from './ConfirmEntries'
import { LanguageMarks } from './LanguageMarks'
import { contentText } from './list-words'

/** The most the server gives at once. */
const EXPORT_SIZE = 100

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

function SkeletonLine({
  typography,
  width,
}: {
  typography: 'body600' | 'caption'
  width: string
}) {
  return (
    <Text alignItems="center" display="flex" typography={typography}>
      {'\u200b'}
      <Skeleton height="12px" width={width} />
    </Text>
  )
}

/** Everything in a collection. Figma: CT-05 (10:8624). */
export function ContentList({
  addressOf,
  apiPath,
  label,
  labelKo,
}: {
  /** Address of an entry, or of a new one, that leads back to this list. */
  addressOf: (id: string) => string
  apiPath: string
  label: string
  labelKo?: string
}) {
  const locale = useLocale()
  const name = locale === 'ko' ? (labelKo ?? label) : label
  const text = contentText(locale, name)
  const words = listText(locale)
  const router = useRouter()
  const mutate = useMutate()
  const { change, query } = useListQuery()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const [selected, setSelected] = useState<string[]>([])
  const [asking, setAsking] = useState<{
    action: 'delete' | 'unpublish'
    entries: ContentEntry[]
  } | null>(null)
  const [busy, setBusy] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    contentPageQuery(apiPath, query),
  )
  const entries = data?.entries ?? []
  const total = data?.total ?? 0
  const languages = useQuery(siteLanguagesQuery).data ?? []
  // Only what is on the page can be selected.
  const chosen = entries.filter(({ id }) => selected.includes(id))
  const filtered = Boolean(query.search || query.status || query.incomplete)

  const people = [...new Set(entries.map(({ updatedBy }) => updatedBy))]
  const names = useQueries({ queries: people.map(accountNameQuery) })
  const nameOf = (username: string) =>
    names[people.indexOf(username)]?.data ?? ''

  const day = (value: string) =>
    new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone }).format(
      new Date(value),
    )

  // The last page may be gone after deleting.
  const lastPage = Math.max(1, Math.ceil(total / query.pageSize))
  const outside = Boolean(data) && !isPlaceholderData && query.page > lastPage
  useEffect(() => {
    if (outside) change({ page: lastPage })
  })

  const search = useCallback(
    (value: string) => change({ search: value }),
    [change],
  )

  if (error instanceof ContentRequestError && error.status === 403) {
    return <ErrorPage kind="forbidden" />
  }

  const toggle = (ids: string[], on: boolean) =>
    setSelected((current) =>
      on
        ? [...new Set([...current, ...ids])]
        : current.filter((id) => !ids.includes(id)),
    )

  /** Sends one request per entry and tells which ones went wrong. */
  const each = async (
    targets: ContentEntry[],
    send: (id: string) => Promise<unknown>,
  ) => {
    setBusy(true)
    const failures: { cause: unknown; id: string }[] = []
    for (const { id } of targets) {
      try {
        await send(id)
      } catch (cause) {
        failures.push({ cause, id })
      }
    }
    setSelected(failures.map(({ id }) => id))
    await refetch()
    setBusy(false)
    return failures
  }

  const publish = async () => {
    const drafts = chosen.filter(({ status }) => status === 'draft')
    const failures = await each(drafts, (id) =>
      mutate(`${apiPath}/${id}/publish`, 'POST'),
    )
    const done = drafts.length - failures.length
    const language = languageName(languages[0] ?? 'ko', locale)
    const incomplete = failures.every(
      ({ cause }) =>
        cause instanceof ContentRequestError &&
        cause.body.code === 'INCOMPLETE',
    )
    if (failures.length === 0) showToast(text.published(done))
    else if (!incomplete)
      showToast(text.failed.publish(failures.length), 'error')
    else if (done) {
      showToast(text.partly(done, failures.length, language), 'error')
    } else showToast(text.refused(failures.length, language), 'error')
  }

  const confirm = async () => {
    if (!asking) return
    const { action } = asking
    const targets =
      action === 'delete'
        ? asking.entries
        : asking.entries.filter(({ status }) => status === 'published')
    setAsking(null)
    const failures = await each(targets, (id) =>
      action === 'delete'
        ? mutate(`${apiPath}/${id}`, 'DELETE')
        : mutate(`${apiPath}/${id}/unpublish`, 'POST'),
    )
    const done = targets.length - failures.length
    if (failures.length)
      showToast(text.failed[action](failures.length), 'error')
    else {
      showToast(
        action === 'delete' ? text.deleted(done) : text.unpublished(done),
      )
    }
  }

  const download = async () => {
    try {
      const all: ContentEntry[] = []
      for (let page = 1, more = true; more; page += 1) {
        const next = await loadPage(apiPath, {
          ...query,
          page,
          pageSize: EXPORT_SIZE,
        })
        all.push(...next.entries)
        more = next.entries.length > 0 && all.length < next.total
      }
      const writers = [...new Set(all.map(({ updatedBy }) => updatedBy))]
      const called = new Map(
        await Promise.all(
          writers.map(
            async (writer) => [writer, await accountName(writer)] as const,
          ),
        ),
      )
      await downloadExcel(
        `${name}_${day(new Date().toISOString())}`,
        [
          text.columns.title,
          text.columns.slug,
          text.columns.status,
          ...languages.map(nativeName),
          text.columns.updated,
          text.columns.editor,
        ],
        all.map((entry) => [
          entry.title || text.untitled,
          `/${entry.slug}`,
          text.statuses[entry.status],
          ...languages.map((code) => {
            const found = entry.languages.find((item) => item.locale === code)
            return text.states[found?.state ?? 'missing']
          }),
          day(entry.updatedAt),
          called.get(entry.updatedBy) ?? entry.updatedBy,
        ]),
      )
    } catch {
      showToast(text.downloadFailed, 'error')
    }
  }

  const clear = () => {
    setSelected([])
    change({ incomplete: '', search: '', status: '' })
  }
  const apply = (values: Partial<ListQuery>) => {
    setSelected([])
    change(values)
  }

  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => router.push(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const all = entries.length > 0 && chosen.length === entries.length
  const selectAll = (visible: boolean) => (
    <Checkbox
      aria-label={visible ? undefined : words.selectAll}
      checked={all}
      indeterminate={chosen.length > 0 && !all}
      onChange={(on) =>
        toggle(
          entries.map(({ id }) => id),
          on,
        )
      }
    >
      {visible ? words.selectAll : undefined}
    </Checkbox>
  )
  const removeButton = (entry: ContentEntry) => (
    <IconButton
      aria-label={text.deleteRow(entry.title || text.untitled)}
      disabled={busy}
      onClick={() => setAsking({ action: 'delete', entries: [entry] })}
    >
      <TrashIcon aria-hidden="true" size={20} />
    </IconButton>
  )
  const titleLink = (entry: ContentEntry) => (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: 'block',
        overflow: 'hidden',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: 'nowrap',
      })}
      href={addressOf(entry.id)}
    >
      {entry.title || text.untitled}
    </Link>
  )
  const sortable = (column: ListQuery['sort'], title: string) => {
    const active = query.sort === column
    const Arrow = query.order === 'asc' ? ArrowUpIcon : ArrowDownIcon
    return (
      <Box
        _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
        alignItems="center"
        as="button"
        bg="transparent"
        border="none"
        borderRadius="4px"
        color="$text"
        cursor="pointer"
        display="flex"
        gap="4px"
        onClick={() =>
          apply({
            order: active
              ? query.order === 'asc'
                ? 'desc'
                : 'asc'
              : column === 'title'
                ? 'asc'
                : 'desc',
            sort: column,
          })
        }
        p="0"
        type="button"
        typography="body700"
      >
        {title}
        {active && (
          <Flex color="$link">
            <Arrow aria-hidden="true" size={16} />
          </Flex>
        )}
      </Box>
    )
  }
  const sortState = (column: ListQuery['sort']) =>
    query.sort === column
      ? query.order === 'asc'
        ? 'ascending'
        : 'descending'
      : 'none'
  const columns = [
    {
      key: 'title',
      sort: 'title' as const,
      title: text.columns.title,
      width: 'auto',
    },
    { key: 'status', title: text.columns.status, width: '120px' },
    ...(languages.length > 1
      ? [{ key: 'languages', title: text.columns.languages, width: '260px' }]
      : []),
    {
      key: 'updated',
      sort: 'updatedAt' as const,
      title: text.columns.updated,
      width: '140px',
    },
    { key: 'editor', title: text.columns.editor, width: '140px' },
  ]

  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data && total === 0 && !isPlaceholderData ? (
      filtered ? (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button onClick={clear} variant="secondary">
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage icon={<FileTextIcon size={24} />} title={text.empty}>
          {addButton}
        </ListMessage>
      )
    ) : null

  return (
    <PageBody
      action={
        <>
          <Box
            display={['block', 'none']}
            selectors={{ '& > button': { px: '13px' } }}
          >
            <Button
              aria-haspopup="dialog"
              aria-label={text.menu}
              onClick={() => setMenuOpen(true)}
              variant="secondary"
            >
              <DotsThreeVerticalIcon aria-hidden="true" size={20} />
            </Button>
          </Box>
          {addButton}
          <ActionSheet
            actions={[
              {
                disabled: total === 0,
                icon: <DownloadSimpleIcon size={16} />,
                label: text.download,
                onSelect: () => void download(),
              },
            ]}
            label={text.menu}
            onClose={() => setMenuOpen(false)}
            open={menuOpen}
          />
        </>
      }
      title={name}
    >
      <VStack gap={['12px', '16px']}>
        <ListTools
          filters={[
            {
              id: 'status',
              label: text.columns.status,
              options: [
                { label: text.allStatuses, value: '' },
                { label: text.statuses.draft, value: 'draft' },
                { label: text.statuses.published, value: 'published' },
              ],
              value: query.status,
            },
            ...(languages.length > 1
              ? [
                  {
                    id: 'incomplete',
                    label: text.language,
                    options: [
                      { label: text.allLanguages, value: '' },
                      ...languages.map((code) => ({
                        label: text.incomplete(nativeName(code)),
                        value: code,
                      })),
                    ],
                    value: query.incomplete,
                  },
                ]
              : []),
          ]}
          onChange={apply}
          onSearch={search}
          placeholder={text.search}
          search={query.search}
        >
          <Button
            disabled={total === 0}
            icon={<DownloadSimpleIcon aria-hidden="true" size={20} />}
            onClick={() => void download()}
            variant="secondary"
          >
            {text.download}
          </Button>
        </ListTools>

        {entries.length > 0 && (
          <Flex
            alignItems="center"
            display={['flex', 'none']}
            justifyContent="space-between"
          >
            {selectAll(true)}
            <Text color="$caption" typography="caption">
              {words.total(total)}
            </Text>
          </Flex>
        )}

        {message ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            {message}
          </Box>
        ) : (
          <Box
            aria-busy={!data || isPlaceholderData}
            aria-label={data ? undefined : words.loading}
            opacity={isPlaceholderData ? 0.6 : 1}
          >
            <Box
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              display={['none', 'block']}
              overflowX="auto"
            >
              <Box
                aria-label={name}
                as="table"
                borderCollapse="collapse"
                minW={languages.length > 1 ? '960px' : '720px'}
                tableLayout="fixed"
                w="100%"
              >
                <thead>
                  <Box as="tr" bg="$gray100" h="48px">
                    <Box
                      {...cell}
                      as="th"
                      borderColor="$border"
                      pr="0"
                      scope="col"
                      w="48px"
                    >
                      {selectAll(false)}
                    </Box>
                    {columns.map((column) => (
                      <Box
                        key={column.key}
                        {...cell}
                        aria-sort={
                          column.sort ? sortState(column.sort) : undefined
                        }
                        as="th"
                        borderColor="$border"
                        color="$text"
                        scope="col"
                        styleVars={{ width: column.width }}
                        typography="body700"
                        w="var(--width)"
                      >
                        {column.sort
                          ? sortable(column.sort, column.title)
                          : column.title}
                      </Box>
                    ))}
                    <Box
                      {...cell}
                      aria-label={text.delete}
                      as="th"
                      borderColor="$border"
                      scope="col"
                      w="64px"
                    />
                  </Box>
                </thead>
                <tbody>
                  {!data &&
                    [0, 1, 2, 3, 4].map((row) => (
                      <Box key={row} as="tr" h="64px">
                        <Box {...cell} as="td" colSpan={columns.length + 2}>
                          <Skeleton height="12px" width="320px" />
                        </Box>
                      </Box>
                    ))}
                  {entries.map((entry) => (
                    <Box
                      key={entry.id}
                      _hover={{
                        bg: selected.includes(entry.id)
                          ? '$primaryBg'
                          : '$gray100',
                      }}
                      as="tr"
                      bg={
                        selected.includes(entry.id)
                          ? '$primaryBg'
                          : 'transparent'
                      }
                      cursor="pointer"
                      h="64px"
                      onClick={(event: React.MouseEvent<HTMLElement>) => {
                        const control = (event.target as Element).closest(
                          'a,button,label,input',
                        )
                        if (!control) router.push(addressOf(entry.id))
                      }}
                    >
                      <Box {...cell} as="td" pr="0">
                        <Checkbox
                          aria-label={text.selectRow(
                            entry.title || text.untitled,
                          )}
                          checked={selected.includes(entry.id)}
                          onChange={(on) => toggle([entry.id], on)}
                        />
                      </Box>
                      <Box {...cell} as="td">
                        <VStack gap="2px">
                          {titleLink(entry)}
                          <Text
                            color="$caption"
                            overflow="hidden"
                            textOverflow="ellipsis"
                            typography="caption"
                            whiteSpace="nowrap"
                          >
                            /{entry.slug}
                          </Text>
                        </VStack>
                      </Box>
                      <Box {...cell} as="td">
                        <Flex>
                          <Badge
                            tone={
                              entry.status === 'published'
                                ? 'success'
                                : 'neutral'
                            }
                          >
                            {text.statuses[entry.status]}
                          </Badge>
                        </Flex>
                      </Box>
                      {languages.length > 1 && (
                        <Box {...cell} as="td">
                          <LanguageMarks
                            languages={entry.languages}
                            text={text}
                          />
                        </Box>
                      )}
                      <Box {...cell} as="td" color="$text" typography="body">
                        {day(entry.updatedAt)}
                      </Box>
                      <Box
                        {...cell}
                        as="td"
                        color="$text"
                        overflow="hidden"
                        textOverflow="ellipsis"
                        typography="body"
                        whiteSpace="nowrap"
                      >
                        {nameOf(entry.updatedBy)}
                      </Box>
                      <Box {...cell} as="td" px="12px">
                        {removeButton(entry)}
                      </Box>
                    </Box>
                  ))}
                </tbody>
              </Box>
            </Box>

            <VStack
              as="ul"
              display={['flex', 'none']}
              gap="8px"
              listStyle="none"
              m="0"
              p="0"
            >
              {!data &&
                [0, 1, 2].map((row) => (
                  <VStack
                    key={row}
                    as="li"
                    bg="$containerBackground"
                    border="solid 1px $borderLight"
                    borderRadius="12px"
                    gap="6px"
                    p="16px"
                  >
                    {/* Lines as high as those of a card, so nothing moves. */}
                    <SkeletonLine typography="body600" width="160px" />
                    <SkeletonLine typography="caption" width="96px" />
                    <SkeletonLine typography="caption" width="200px" />
                    <Flex alignItems="center" h="24px">
                      <Skeleton height="12px" width="120px" />
                    </Flex>
                  </VStack>
                ))}
              {entries.map((entry) => (
                <Flex
                  key={entry.id}
                  as="li"
                  bg={
                    selected.includes(entry.id)
                      ? '$primaryBg'
                      : '$containerBackground'
                  }
                  border="solid 1px"
                  borderColor={
                    selected.includes(entry.id) ? '$primary' : '$borderLight'
                  }
                  borderRadius="12px"
                  gap="12px"
                  p="16px"
                >
                  <Box flexShrink={0} pt="2px">
                    <Checkbox
                      aria-label={text.selectRow(entry.title || text.untitled)}
                      checked={selected.includes(entry.id)}
                      onChange={(on) => toggle([entry.id], on)}
                    />
                  </Box>
                  <VStack flex="1" gap="6px" minW="0">
                    {titleLink(entry)}
                    <Text
                      color="$caption"
                      overflowWrap="anywhere"
                      typography="caption"
                    >
                      /{entry.slug}
                    </Text>
                    <Text color="$caption" typography="caption">
                      {day(entry.updatedAt)} ·{' '}
                      {text.editedBy(nameOf(entry.updatedBy))}
                    </Text>
                    <Flex
                      alignItems="center"
                      columnGap="10px"
                      flexWrap="wrap"
                      rowGap="6px"
                    >
                      <Badge
                        tone={
                          entry.status === 'published' ? 'success' : 'neutral'
                        }
                      >
                        {text.statuses[entry.status]}
                      </Badge>
                      {languages.length > 1 && (
                        <LanguageMarks
                          languages={entry.languages}
                          text={text}
                        />
                      )}
                    </Flex>
                  </VStack>
                  <Box flexShrink={0} m="-8px">
                    {removeButton(entry)}
                  </Box>
                </Flex>
              ))}
            </VStack>
          </Box>
        )}

        {total > 0 && (
          <ListPages
            onChange={(page) => {
              setSelected([])
              change({ page })
            }}
            onPageSize={(pageSize) => apply({ pageSize })}
            page={query.page}
            pageSize={query.pageSize}
            total={total}
          />
        )}
        {chosen.length > 0 && (
          <SelectionBar count={chosen.length} onClear={() => setSelected([])}>
            <Button
              disabled={
                busy || chosen.every(({ status }) => status === 'published')
              }
              onClick={() => void publish()}
              variant="secondary"
            >
              {text.publish}
            </Button>
            <Button
              disabled={
                busy || chosen.every(({ status }) => status === 'draft')
              }
              onClick={() =>
                setAsking({ action: 'unpublish', entries: chosen })
              }
              variant="secondary"
            >
              {text.unpublish}
            </Button>
            <Button
              disabled={busy}
              icon={
                <Flex color="$caption">
                  <TrashIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => setAsking({ action: 'delete', entries: chosen })}
              variant="secondary"
            >
              {text.delete}
            </Button>
          </SelectionBar>
        )}
      </VStack>
      {asking && (
        <ConfirmEntries
          action={asking.action}
          entries={asking.entries}
          onClose={() => setAsking(null)}
          onConfirm={() => void confirm()}
          text={text}
        />
      )}
    </PageBody>
  )
}
