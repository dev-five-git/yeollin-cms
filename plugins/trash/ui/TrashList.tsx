'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { InfoIcon } from '@phosphor-icons/react/dist/ssr/Info'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { SelectionBar } from '@/components/list/SelectionBar'
import { accountNameQuery } from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import { focusAt } from '@/lib/focus'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type BlockedItem,
  daysUntil,
  isContent,
  lossesOf,
  purgeItems,
  type Restored,
  restoreItems,
  type TakenSlug,
  type TrashConditions,
  trashQuery,
} from './api'
import { BlockedDialog } from './BlockedDialog'
import { PurgeDialog } from './PurgeDialog'
import { RestoreDialog } from './RestoreDialog'
import { trashText } from './trash-text'
import { type TrashRow, TrashRows } from './TrashRows'

/** What people deleted in the last 30 days. Figma: SY-05 (10:19824). */
export function TrashList() {
  const locale = useLocale()
  const text = trashText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const [conditions, setConditions] = useState<TrashConditions>({
    kind: '',
    order: 'desc',
    page: 1,
    pageSize: PAGE_SIZES[0],
    search: '',
  })
  const [selected, setSelected] = useState<string[]>([])
  const [purging, setPurging] = useState<{
    losses: string[]
    rows: TrashRow[]
  } | null>(null)
  const [taken, setTaken] = useState<TakenSlug | null>(null)
  const [blocked, setBlocked] = useState<BlockedItem | null>(null)
  const [busy, setBusy] = useState(false)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    trashQuery(conditions),
  )
  const items = data?.items ?? []
  const kinds = data?.kinds ?? []
  const total = data?.total ?? 0
  const filtered = Boolean(conditions.search || conditions.kind)
  // An empty trash has nothing to look for.
  const searchable = total > 0 || filtered || !data

  const people = [...new Set(items.map(({ deletedBy }) => deletedBy))]
  const names = useQueries({ queries: people.map(accountNameQuery) })
  const kindOf = (kind: string) => kinds.find(({ name }) => name === kind)
  const kindTitle = (kind: string) => kindOf(kind)?.title[locale] ?? kind
  const rows = items.map((item): TrashRow => ({
    ...item,
    days: daysUntil(item.expiresAt, timeZone),
    deletedTime: timeAt(item.deletedAt, timeZone),
    expiresDay: timeAt(item.expiresAt, timeZone).slice(0, 10),
    kindTitle: kindTitle(item.kind),
    person: names[people.indexOf(item.deletedBy)]?.data ?? '',
    title: item.name || text.untitled,
  }))
  // Only what is on the page can be selected.
  const chosen = rows.filter(({ id }) => selected.includes(id))

  /** Other conditions start at the first page again. */
  const change = (next: Partial<TrashConditions>) => {
    setSelected([])
    setConditions({ ...conditions, page: 1, ...next })
  }

  // The last page may be gone after restoring.
  const lastPage = Math.max(1, Math.ceil(total / conditions.pageSize))
  const outside =
    Boolean(data) && !isPlaceholderData && conditions.page > lastPage
  if (outside) setConditions({ ...conditions, page: lastPage })

  /** Pages, media, and the numbers of the dashboard may be different now. */
  const reload = () => client.invalidateQueries()

  /** What to tell about one that is back. */
  const restoredNote = (kind: string, name: string) => {
    const title = name || text.untitled
    const note = kindOf(kind)?.restoredNote?.[locale]
    return (
      note?.replace('{name}', () => title) ??
      text.restoredOne(title, kindTitle(kind), isContent(kind))
    )
  }

  /** What to add about several that are back, each thing once. */
  const severalNotes = (rows: TrashRow[], { restored }: Restored) => [
    ...new Set(
      rows
        .filter(({ id }) => restored.includes(id))
        .map(({ kind }) => kindOf(kind)?.severalNote?.[locale])
        .filter((note) => note !== undefined),
    ),
  ]

  /** Why some of several are still here. */
  const report = (
    done: number,
    { blocked, taken }: Restored,
    notes: string[],
  ) => {
    const named = (left: { name: string }[]) =>
      left.length > 1
        ? `${left[0].name || text.untitled} ${text.more(left.length - 1)}`
        : left[0].name || text.untitled
    const reasons = [...new Set(blocked.map(({ title }) => title[locale]))]
    showToast(
      [
        text.partly(done, blocked.length + taken.length, blocked.length > 0),
        ...notes,
        ...(taken.length > 0 ? [`${named(taken)}: ${text.chooseSlug}`] : []),
        ...reasons.map((reason) => {
          const same = blocked.filter(({ title }) => title[locale] === reason)
          return `${named(same)}: ${reason}`
        }),
      ].join('\n'),
      'error',
    )
  }

  /** On with what takes the place of this row, as its button is gone with it. */
  const goOn = (id: string) =>
    focusAt(
      '[data-restore]',
      rows.findIndex((row) => row.id === id),
      '#trash-empty',
    )

  const restore = async (targets: TrashRow[]) => {
    setBusy(true)
    try {
      const answer = await restoreItems(targets.map(({ id }) => id))
      const done = answer.restored.length
      const left = [...answer.taken, ...answer.blocked]
      if (targets.length > 1) setSelected(left.map(({ id }) => id))
      await reload()
      if (targets.length === 1 && left.length > 0) {
        setTaken(answer.taken[0] ?? null)
        setBlocked(answer.blocked[0] ?? null)
      } else if (left.length > 0) {
        report(done, answer, severalNotes(targets, answer))
      } else if (done === 0) {
        showToast(text.gone, 'info')
      } else if (targets.length === 1) {
        showToast(restoredNote(targets[0].kind, targets[0].name))
      } else {
        showToast(
          [text.restored(done), ...severalNotes(targets, answer)].join(' '),
        )
      }
    } catch {
      showToast(text.restoreFailed, 'error')
    }
    setBusy(false)
    goOn(targets[0].id)
  }

  /** Brings back what an item belongs to, and then the item. */
  const restoreBoth = async ({ first, id }: BlockedItem) => {
    if (!first) return
    setBlocked(null)
    setBusy(true)
    try {
      const answer = await restoreItems([first.id, id])
      await reload()
      if (answer.restored.includes(first.id)) {
        showToast(restoredNote(first.kind, first.name))
      } else if (answer.taken.length > 0) setTaken(answer.taken[0])
      else showToast(text.gone, 'info')
    } catch {
      showToast(text.restoreFailed, 'error')
    }
    setBusy(false)
    goOn(id)
  }

  const restoreAs = async ({ id, name }: TakenSlug, slug: string) => {
    try {
      const answer = await restoreItems([id], slug)
      if (answer.taken.length > 0) return 'taken'
      const kind = items.find((item) => item.id === id)?.kind ?? ''
      setSelected([])
      await reload()
      if (answer.restored.length > 0) showToast(restoredNote(kind, name))
      else showToast(text.gone, 'info')
      goOn(id)
      return 'done'
    } catch {
      showToast(text.restoreFailed, 'error')
      return 'failed'
    }
  }
  const slugNote = ({ id, slug }: TakenSlug) => {
    const kind = items.find((item) => item.id === id)?.kind ?? ''
    const note = kindOf(kind)?.slugNote?.[locale]
    return note?.replace('{slug}', () => slug) ?? text.slugNote(slug)
  }

  /** Asks before, with everything that would be gone. */
  const askToPurge = async (rows: TrashRow[]) => {
    setBusy(true)
    try {
      const notes = await lossesOf(rows.map(({ id }) => id))
      setPurging({ losses: notes.map((note) => note[locale]), rows })
    } catch {
      showToast(text.purgeFailed, 'error')
    }
    setBusy(false)
  }

  const purge = async (targets: TrashRow[]) => {
    setPurging(null)
    setBusy(true)
    try {
      const { purged } = await purgeItems(targets.map(({ id }) => id))
      setSelected([])
      const index = rows.findIndex(({ id }) => id === targets[0].id)
      await reload()
      focusAt('[data-purge]', index, '#trash-empty')
      if (purged > 0) showToast(text.purged(purged))
      else showToast(text.gone, 'info')
    } catch {
      showToast(text.purgeFailed, 'error')
    }
    setBusy(false)
  }

  const all = rows.length > 0 && chosen.length === rows.length
  const selectAll = (visible: boolean) => (
    <LabeledCheckbox
      aria-label={visible ? undefined : words.selectAll}
      checked={all}
      indeterminate={chosen.length > 0 && !all}
      onChange={(on) => setSelected(on ? rows.map(({ id }) => id) : [])}
    >
      {visible ? words.selectAll : undefined}
    </LabeledCheckbox>
  )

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
          <Button
            onClick={() => change({ kind: '', search: '' })}
            variant="secondary"
          >
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage
          icon={<FolderIcon size={24} />}
          title={text.empty}
          titleId="trash-empty"
        />
      )
    ) : null

  return (
    <PageBody title={text.title}>
      <VStack gap="16px">
        <Flex
          alignItems={['flex-start', 'center']}
          bg="$gray100"
          borderRadius="8px"
          gap="8px"
          mb={['0', '8px']}
          mt={['0', searchable ? '-8px' : '0']}
          px="16px"
          py="10px"
        >
          <Flex aria-hidden="true" color="$caption" flexShrink={0}>
            <InfoIcon size={20} />
          </Flex>
          <Text color="$text" flex="1" typography="body" wordBreak="keep-all">
            {text.note}
          </Text>
        </Flex>
        {searchable && (
          <ListTools
            filters={
              // One kind leaves nothing to choose.
              kinds.length > 1
                ? [
                    {
                      id: 'kind',
                      label: text.columns.kind,
                      options: [
                        { label: text.allKinds, value: '' },
                        ...kinds.map(({ name, title }) => ({
                          label: title[locale],
                          value: name,
                        })),
                      ],
                      value: conditions.kind,
                    },
                  ]
                : []
            }
            onChange={change}
            onSearch={(search) => change({ search })}
            placeholder={text.search}
            search={conditions.search}
          />
        )}

        {rows.length > 0 && (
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
            <TrashRows
              busy={busy}
              oldestFirst={conditions.order === 'asc'}
              onPurge={(row) => void askToPurge([row])}
              onRestore={(row) => void restore([row])}
              onSelect={(id, on) =>
                setSelected((current) =>
                  on ? [...current, id] : current.filter((one) => one !== id),
                )
              }
              onSort={() =>
                change({ order: conditions.order === 'asc' ? 'desc' : 'asc' })
              }
              rows={data && rows}
              selectAll={selectAll(false)}
              selected={selected}
              text={text}
            />
          </Box>
        )}

        {total > 0 && (
          <ListPages
            onChange={(page) => change({ page })}
            onPageSize={(pageSize) => change({ pageSize })}
            page={conditions.page}
            pageSize={conditions.pageSize}
            total={total}
          />
        )}
        {chosen.length > 0 && (
          <SelectionBar count={chosen.length} onClear={() => setSelected([])}>
            <Button
              disabled={busy}
              icon={
                <Flex color="$caption">
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => void restore(chosen)}
              variant="secondary"
            >
              {text.restore}
            </Button>
            <Button
              disabled={busy}
              icon={<TrashIcon aria-hidden="true" size={20} />}
              onClick={() => void askToPurge(chosen)}
              variant="danger"
            >
              {text.purge}
            </Button>
          </SelectionBar>
        )}
      </VStack>
      {purging && (
        <PurgeDialog
          losses={purging.losses}
          names={purging.rows.map(({ title }) => title)}
          onClose={() => setPurging(null)}
          onConfirm={() => void purge(purging.rows)}
          text={text}
        />
      )}
      {taken && (
        <RestoreDialog
          note={slugNote(taken)}
          onClose={() => setTaken(null)}
          onRestore={(slug) => restoreAs(taken, slug)}
          taken={taken}
          text={text}
        />
      )}
      {blocked && (
        <BlockedDialog
          item={blocked}
          locale={locale}
          onClose={() => setBlocked(null)}
          onRestore={() => void restoreBoth(blocked)}
          text={text}
        />
      )}
    </PageBody>
  )
}
