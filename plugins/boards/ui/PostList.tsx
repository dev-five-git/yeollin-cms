'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { useCallback, useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { ConfirmEntries } from '@/components/content/ConfirmEntries'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import { useKeepsDeleted } from '@/components/layout/build-context'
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
import { ContentRequestError, useMutate } from '@/lib/content'
import {
  accountName,
  accountNameQuery,
  languageName,
  nativeName,
} from '@/lib/content-edit'
import { downloadExcel } from '@/lib/excel'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { type Board, boardsQuery } from './api'
import { BOARDS_PATH } from './Boards'
import { deletionEffect, unpublishEffect } from './post-effects'
import {
  isPublished,
  loadPosts,
  NO_CATEGORY,
  type Post,
  type PostQuery,
  POSTS_API,
  postsQuery,
} from './posts-api'
import { postsText, STATUS_TONES } from './posts-text'
import { CHANGE_TONES, reviewText } from './review-text'

/** The most the server gives at once. */
const EXPORT_SIZE = 100

const STATUSES = [
  'draft',
  'inReview',
  'rejected',
  'scheduled',
  'published',
  'ended',
  'unpublished',
] as const

/** Of changes that visitors do not see yet. Nothing if there are none. */
const changeStateOf = ({ edit, review }: Post) =>
  edit ? (review?.state ?? 'edited') : undefined

/** Everything in a board. Figma: CT-03 (10:28342). */
export function PostList({
  board,
  isAdmin,
}: {
  board: Board
  isAdmin: boolean
}) {
  const locale = useLocale()
  const text = postsText(locale)
  const { shared } = text
  const review = reviewText(locale)
  const client = useQueryClient()
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const mutate = useMutate()
  const { change, query } = useListQuery({
    filters: ['category'],
    keep: ['board'],
    sort: 'publishedAt',
    statuses: [...STATUSES],
  })
  const site = useQuery(siteQuery).data
  const owner = site?.defaultLocale ?? 'ko'
  const timeZone = site?.timeZone ?? 'Asia/Seoul'
  const languages = useQuery(siteLanguagesQuery).data ?? []
  const [asking, setAsking] = useState<{
    action: 'delete' | 'unpublish'
    posts: Post[]
  } | null>(null)
  const [menuOpen, setMenuOpen] = useState(false)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    postsQuery(board.id, query),
  )
  const posts = data?.entries ?? []
  const total = data?.total ?? 0
  const selection = useSelection(posts, async () => {
    // The settings and the menu of boards tell how many posts there are.
    void client.invalidateQueries({ queryKey: boardsQuery.queryKey })
    await refetch()
  })
  const { busy, chosen, clear: unselect, each } = selection

  const name = nameOf(board.names, locale, owner)
  const titleOf = ({ title }: Post) => title || shared.untitled
  const categoryOf = ({ categoryId }: Post) => {
    const found = board.categories.find(({ id }) => id === categoryId)
    return found && nameOf(found.names, locale, owner)
  }
  const people = [...new Set(posts.map(({ author }) => author))]
  const names = useQueries({ queries: people.map(accountNameQuery) })
  const writerOf = ({ author }: Post) => names[people.indexOf(author)]?.data
  const day = (value: string) =>
    new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone }).format(
      new Date(value),
    )
  const dayOf = ({ endsOn, firstPublishedAt, publishedAt, status }: Post) => {
    const time = publishedAt ?? firstPublishedAt
    if (!time) return undefined
    const first = day(time)
    if (status === 'scheduled') return text.plannedFor(first)
    if (status !== 'ended' || !endsOn) return first
    const sameYear = endsOn.slice(0, 5) === first.slice(0, 5)
    return `${first} ~ ${sameYear ? endsOn.slice(5) : endsOn}`
  }

  const changesOf = (post: Post) => {
    const state = changeStateOf(post)
    return state && review.apart[state]
  }

  const addressOf = (id: string) => {
    const next = new URLSearchParams(params)
    next.set('edit', id)
    return `${pathname}?${next}`
  }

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
  const apply = (values: Partial<PostQuery>) => {
    unselect()
    change(values)
  }
  const clear = () =>
    apply({ category: '', incomplete: '', search: '', status: '' })

  /** What someone else can approve: posts that are not on the site, or changes. */
  const canAsk = ({ edit, review, status }: Post) =>
    review?.state !== 'requested' && (!isPublished(status) || Boolean(edit))
  const ask = async () => {
    const targets = chosen.filter(canAsk)
    const failures = await each(targets, (id) =>
      mutate(`${POSTS_API}/${id}/review`, 'POST'),
    )
    report(targets.length - failures.length, failures, {
      done: review.list.asked,
      failed: review.list.failed,
      refused: review.list.refused,
    })
  }

  const publish = async () => {
    const targets = chosen.filter(({ status }) => !isPublished(status))
    let planned = 0
    const failures = await each(targets, async (id) => {
      const post = await mutate<Post>(`${POSTS_API}/${id}/publish`, 'POST')
      if (post.status === 'scheduled') planned += 1
    })
    const published = targets.length - failures.length - planned
    report(published + planned, failures, {
      done: () =>
        published && planned
          ? text.publishing.both(published, planned)
          : planned
            ? text.publishing.planned(planned)
            : shared.published(published),
      failed: shared.failed.publish,
      refused: shared.refused,
    })
  }

  /** How many went well, and what to do about the others. */
  const report = (
    done: number,
    failures: { cause: unknown }[],
    words: {
      done: (count: number) => string
      failed: (count: number) => string
      /** Those that lack a text, if nothing went well. */
      refused: (count: number, language: string) => string
    },
  ) => {
    const codes = failures.map(({ cause }) =>
      cause instanceof ContentRequestError ? cause.body.code : undefined,
    )
    const count = (code: string) =>
      codes.filter((other) => other === code).length
    const incomplete = count('INCOMPLETE')
    const late = count('PAST_TIME')
    const over = count('END_TOO_EARLY')
    const others = failures.length - incomplete - late - over
    const language = languageName(languages[0] ?? owner, locale)
    const sentences = [
      done && words.done(done),
      incomplete &&
        (done
          ? shared.check(incomplete, language)
          : words.refused(incomplete, language)),
      late && text.publishing.late(late),
      over && text.publishing.over(over),
      others && words.failed(others),
    ]
    showToast(
      sentences.filter(Boolean).join(' '),
      failures.length > 0 ? 'error' : undefined,
    )
  }

  const confirm = async () => {
    if (!asking) return
    const { action } = asking
    const removing = action === 'delete'
    const targets = removing
      ? asking.posts
      : asking.posts.filter(({ status }) => isPublished(status))
    setAsking(null)
    const failures = await each(targets, (id) =>
      removing
        ? mutate(`${POSTS_API}/${id}`, 'DELETE')
        : mutate(`${POSTS_API}/${id}/unpublish`, 'POST'),
    )
    const done = targets.length - failures.length
    if (failures.length) {
      showToast(shared.failed[action](failures.length), 'error')
    } else showToast(removing ? shared.deleted(done) : shared.unpublished(done))
  }

  const download = async () => {
    try {
      const all: Post[] = []
      for (let page = 1, more = true; more; page += 1) {
        const next = await loadPosts(board.id, {
          ...query,
          page,
          pageSize: EXPORT_SIZE,
        })
        all.push(...next.entries)
        more = next.entries.length > 0 && all.length < next.total
      }
      const writers = [...new Set(all.map(({ author }) => author))]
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
          text.number,
          shared.columns.title,
          ...(board.categoriesEnabled ? [text.category] : []),
          shared.columns.status,
          ...languages.map(nativeName),
          text.author,
          text.publishedAt,
        ],
        all.map((post) => [
          String(post.number),
          titleOf(post),
          ...(board.categoriesEnabled ? [categoryOf(post) ?? ''] : []),
          [text.statuses[post.status], changesOf(post)]
            .filter(Boolean)
            .join(' · '),
          ...languages.map((code) => {
            const found = post.languages.find((item) => item.locale === code)
            return shared.states[found?.state ?? 'missing']
          }),
          called.get(post.author) ?? post.author,
          dayOf(post) ?? '',
        ]),
      )
    } catch {
      showToast(shared.downloadFailed, 'error')
    }
  }

  const keepsDeleted = useKeepsDeleted()
  /** A line about posts of which only the changes stay. */
  const onlyChanges = (words: (count: number) => string) => {
    const count = asking?.posts.filter(({ edit }) => edit).length ?? 0
    return count > 0 ? `\n${words(count)}` : ''
  }
  const several = languages.length > 1
  const openSettings = () => router.push(`${BOARDS_PATH}?edit=${board.id}`)
  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => router.push(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const title = (post: Post) => (
    <Flex alignItems="center" gap="6px" minW="0">
      {board.pinningEnabled && post.pinned && (
        <Badge tone="primary">{text.pinned}</Badge>
      )}
      <EntryLink href={addressOf(post.id)}>{titleOf(post)}</EntryLink>
    </Flex>
  )
  const badges = (post: Post) => {
    const state = changeStateOf(post)
    return (
      <>
        <Badge tone={STATUS_TONES[post.status]}>
          {text.statuses[post.status]}
        </Badge>
        {state && (
          <Badge tone={CHANGE_TONES[state]}>{review.apart[state]}</Badge>
        )}
      </>
    )
  }
  const cellOf = (value?: string | null) => (
    <CellText muted={!value}>{value || '-'}</CellText>
  )
  const wide = languages.length > 5 ? 266 : 240
  const columns: EntryColumn<Post>[] = [
    {
      cell: title,
      key: 'title',
      sort: 'title',
      title: shared.columns.title,
    },
    ...(board.categoriesEnabled
      ? [
          {
            cell: (post: Post) => cellOf(categoryOf(post)),
            key: 'category',
            title: text.category,
            width: '96px',
          },
        ]
      : []),
    {
      cell: (post) => (
        <Flex alignItems="flex-start" flexDirection="column" gap="4px">
          {badges(post)}
        </Flex>
      ),
      key: 'status',
      title: shared.columns.status,
      width: '144px',
    },
    ...(several
      ? [
          {
            cell: (post: Post) => (
              <LanguageMarks languages={post.languages} text={shared} />
            ),
            key: 'languages',
            title: shared.columns.languages,
            width: columnWidth(
              Math.min(marksWidth(languages.length), wide),
              wide,
            ),
          },
        ]
      : []),
    {
      cell: (post) => cellOf(writerOf(post)),
      key: 'author',
      title: text.author,
      width: '120px',
    },
    {
      cell: (post) => cellOf(dayOf(post)),
      key: 'published',
      sort: 'publishedAt',
      title: text.publishedAt,
      // For "2026-12-29, scheduled".
      width: locale === 'en' ? '208px' : '180px',
    },
  ]
  const downloadAction = {
    disabled: total === 0,
    icon: <DownloadSimpleIcon size={16} />,
    label: shared.download,
    onSelect: () => void download(),
  }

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
              aria-label={shared.menu}
              onClick={() => setMenuOpen(true)}
              variant="secondary"
            >
              <DotsThreeVerticalIcon aria-hidden="true" size={20} />
            </Button>
          </Box>
          <Flex display={['none', 'flex']} gap="16px">
            {isAdmin && (
              <Button
                icon={<GearSixIcon aria-hidden="true" size={20} />}
                onClick={openSettings}
                variant="secondary"
              >
                {text.settings}
              </Button>
            )}
            <Button
              disabled={total === 0}
              icon={<DownloadSimpleIcon aria-hidden="true" size={20} />}
              onClick={() => void download()}
              variant="secondary"
            >
              {shared.download}
            </Button>
          </Flex>
          {addButton}
          <ActionSheet
            actions={[
              ...(isAdmin
                ? [
                    {
                      icon: <GearSixIcon size={16} />,
                      label: text.settings,
                      onSelect: openSettings,
                    },
                  ]
                : []),
              downloadAction,
            ]}
            label={shared.menu}
            onClose={() => setMenuOpen(false)}
            open={menuOpen}
          />
        </>
      }
      badge={!board.public && <Badge tone="neutral">{text.privateBoard}</Badge>}
      title={name}
    >
      <Flex flexDirection="column" gap={['12px', '16px']}>
        <ListTools
          dense
          filters={[
            ...(board.categoriesEnabled
              ? [
                  {
                    id: 'category',
                    label: text.category,
                    options: [
                      { label: text.allCategories, value: '' },
                      ...board.categories.map((category) => ({
                        label: nameOf(category.names, locale, owner),
                        value: category.id,
                      })),
                      { label: text.noCategory, value: NO_CATEGORY },
                    ],
                    value: query.category,
                  },
                ]
              : []),
            {
              id: 'status',
              label: shared.columns.status,
              options: [
                { label: text.allStatuses, value: '' },
                ...STATUSES.map((status) => ({
                  label: text.statuses[status],
                  value: status,
                })),
              ],
              value: query.status,
            },
            ...(several
              ? [
                  {
                    id: 'incomplete',
                    label: shared.language,
                    options: [
                      { label: shared.allLanguages, value: '' },
                      ...languages.map((code) => ({
                        label: shared.incomplete(nativeName(code)),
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
        />

        <EntryTable
          addressOf={addressOf}
          card={(post) => (
            <>
              {title(post)}
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {[
                  board.categoriesEnabled && categoryOf(post),
                  writerOf(post),
                  dayOf(post),
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </Text>
              <Flex
                alignItems="center"
                columnGap="10px"
                flexWrap="wrap"
                rowGap="6px"
              >
                <Flex flexWrap="wrap" gap="6px">
                  {badges(post)}
                </Flex>
                {several && (
                  <LanguageMarks languages={post.languages} text={shared} />
                )}
              </Flex>
            </>
          )}
          cardSkeleton={
            <>
              <SkeletonLine typography="body600" width="200px" />
              <SkeletonLine typography="caption" width="160px" />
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
          filtered={Boolean(
            query.search || query.category || query.status || query.incomplete,
          )}
          label={name}
          minW={several ? `${LIST_WIDTH}px` : '800px'}
          nameOf={titleOf}
          onClear={clear}
          onRetry={() => void refetch()}
          onSort={apply}
          query={query}
          rowHeight="56px"
          selection={selection}
          stale={isPlaceholderData}
          total={total}
        />

        {total > 0 && (
          <ListPages
            onChange={(page) => apply({ page })}
            onPageSize={(pageSize) => apply({ pageSize })}
            page={query.page}
            pageSize={query.pageSize}
            total={total}
          />
        )}
        {chosen.length > 0 && (
          <SelectionBar count={chosen.length} onClear={unselect}>
            {board.approvalEnabled ? (
              <Button
                disabled={busy || !chosen.some(canAsk)}
                onClick={() => void ask()}
                variant="secondary"
              >
                {review.approval.ask}
              </Button>
            ) : (
              <Button
                disabled={
                  busy || chosen.every(({ status }) => isPublished(status))
                }
                onClick={() => void publish()}
                variant="secondary"
              >
                {shared.publish}
              </Button>
            )}
            <Button
              disabled={
                busy || !chosen.some(({ status }) => isPublished(status))
              }
              onClick={() => setAsking({ action: 'unpublish', posts: chosen })}
              variant="secondary"
            >
              {shared.unpublish}
            </Button>
            <Button
              disabled={busy}
              icon={
                <Flex color="$caption">
                  <TrashIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => setAsking({ action: 'delete', posts: chosen })}
              variant="secondary"
            >
              {shared.delete}
            </Button>
          </SelectionBar>
        )}
      </Flex>
      {asking && (
        <ConfirmEntries
          action={asking.action}
          effect={
            asking.action === 'delete'
              ? deletionEffect(asking.posts, board, text, timeZone) +
                (keepsDeleted ? onlyChanges(review.effects.deleteMany) : '')
              : unpublishEffect(
                  asking.posts.filter(({ status }) => isPublished(status)),
                  board,
                  text,
                )
          }
          entries={asking.posts.map(({ status, title: called }) => ({
            status: isPublished(status) ? 'published' : 'draft',
            title: called,
          }))}
          note={
            asking.action === 'unpublish'
              ? onlyChanges(review.effects.unpublishMany)
              : undefined
          }
          onClose={() => setAsking(null)}
          onConfirm={() => void confirm()}
          text={{
            ...shared,
            unpublishTitle: text.unpublishTitle(
              asking.posts.filter(({ status }) => isPublished(status)).length,
            ),
          }}
        />
      )}
    </PageBody>
  )
}
