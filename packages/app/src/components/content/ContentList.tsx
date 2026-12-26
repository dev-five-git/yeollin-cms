'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useQueries, useQuery } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useCallback, useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import {
  CellText,
  type EntryColumn,
  EntryLink,
  EntryTable,
  SkeletonLine,
} from '@/components/list/EntryTable'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { SelectionBar } from '@/components/list/SelectionBar'
import { useSelection } from '@/components/list/use-selection'
import { columnWidth, LIST_WIDTH, marksWidth } from '@/lib/column-width'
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
  const router = useRouter()
  const mutate = useMutate()
  const { change, query } = useListQuery()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const [asking, setAsking] = useState<{
    action: 'delete' | 'unpublish'
    entries: ContentEntry[]
  } | null>(null)
  const [menuOpen, setMenuOpen] = useState(false)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    contentPageQuery(apiPath, query),
  )
  const entries = data?.entries ?? []
  const total = data?.total ?? 0
  const languages = useQuery(siteLanguagesQuery).data ?? []
  const selection = useSelection(entries, refetch)
  const { busy, chosen, clear: unselect, each } = selection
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
    unselect()
    change({ incomplete: '', search: '', status: '' })
  }
  const apply = (values: Partial<ListQuery>) => {
    unselect()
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
  const removeButton = (entry: ContentEntry) => (
    <IconButton
      aria-label={text.deleteRow(entry.title || text.untitled)}
      disabled={busy}
      onClick={() => setAsking({ action: 'delete', entries: [entry] })}
    >
      <TrashIcon aria-hidden="true" size={20} />
    </IconButton>
  )
  const link = (entry: ContentEntry) => (
    <EntryLink href={addressOf(entry.id)}>
      {entry.title || text.untitled}
    </EntryLink>
  )
  const badge = ({ status }: ContentEntry) => (
    <Badge tone={status === 'published' ? 'success' : 'neutral'}>
      {text.statuses[status]}
    </Badge>
  )
  const columns: EntryColumn<ContentEntry>[] = [
    {
      cell: (entry) => (
        <VStack gap="2px">
          {link(entry)}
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
      ),
      key: 'title',
      sort: 'title',
      title: text.columns.title,
    },
    {
      cell: (entry) => <Flex>{badge(entry)}</Flex>,
      key: 'status',
      title: text.columns.status,
      width: '120px',
    },
    ...(languages.length > 1
      ? [
          {
            cell: (entry: ContentEntry) => (
              <LanguageMarks languages={entry.languages} text={text} />
            ),
            key: 'languages',
            title: text.columns.languages,
            width: columnWidth(
              Math.min(marksWidth(languages.length), 260),
              260,
            ),
          },
        ]
      : []),
    {
      cell: ({ updatedAt }) => <CellText>{day(updatedAt)}</CellText>,
      key: 'updated',
      sort: 'updatedAt',
      title: text.columns.updated,
      width: '140px',
    },
    {
      cell: ({ updatedBy }) => <CellText>{nameOf(updatedBy)}</CellText>,
      key: 'editor',
      title: text.columns.editor,
      width: '140px',
    },
  ]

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

        <EntryTable
          addressOf={addressOf}
          card={(entry) => (
            <>
              {link(entry)}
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
                {badge(entry)}
                {languages.length > 1 && (
                  <LanguageMarks languages={entry.languages} text={text} />
                )}
              </Flex>
            </>
          )}
          cardSkeleton={
            <>
              <SkeletonLine typography="body600" width="160px" />
              <SkeletonLine typography="caption" width="96px" />
              <SkeletonLine typography="caption" width="200px" />
              <Flex alignItems="center" h="24px">
                <Skeleton height="12px" width="120px" />
              </Flex>
            </>
          }
          columns={columns}
          empty={
            <ListMessage icon={<FileTextIcon size={24} />} title={text.empty}>
              {addButton}
            </ListMessage>
          }
          entries={data?.entries}
          failed={Boolean(error)}
          filtered={filtered}
          label={name}
          minW={languages.length > 1 ? `${LIST_WIDTH}px` : '720px'}
          nameOf={({ title }) => title || text.untitled}
          onClear={clear}
          onRetry={() => void refetch()}
          onSort={apply}
          query={query}
          rowAction={{ of: removeButton, title: text.delete }}
          rowHeight="64px"
          selection={selection}
          stale={isPlaceholderData}
          total={total}
        />

        {total > 0 && (
          <ListPages
            onChange={(page) => {
              unselect()
              change({ page })
            }}
            onPageSize={(pageSize) => apply({ pageSize })}
            page={query.page}
            pageSize={query.pageSize}
            total={total}
          />
        )}
        {chosen.length > 0 && (
          <SelectionBar count={chosen.length} onClear={unselect}>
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
