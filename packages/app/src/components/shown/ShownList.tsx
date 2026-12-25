'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { type QueryKey, useQuery, useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { DeleteEntry } from '@/components/entry/DeleteEntry'
import type { EntryRequest } from '@/components/entry/request'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ContentRequestError } from '@/lib/content'
import { todayAt } from '@/lib/days'
import { beside, focusFirst } from '@/lib/focus'
import { useVisit } from '@/lib/leave'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { SHOWINGS, type ShownItem } from './shown'
import type { ShownText } from './shown-text'
import { ShownRows } from './ShownRows'
import { StopShowing } from './StopShowing'

/** What is chosen above the list, and where it is. */
interface Choice {
  page: number
  pageSize: number
  showing: string
}

/** Everything of one kind that a site shows for some days. Figma: CT-09, CT-11. */
export function ShownList<Item extends ShownItem>({
  above,
  action,
  addressOf,
  change,
  empty,
  emptyIcon,
  failed,
  id,
  listKey,
  nameOf,
  noteOf,
  onRetry,
  preview,
  query,
  request,
  rows,
  tabs,
  text,
  total = 0,
}: {
  /** Between the title and the list. */
  above?: ReactNode
  /** Before the button that adds one. */
  action?: ReactNode
  /** Of the editor, for `new` as well. */
  addressOf: (id: string) => string
  change: (next: Partial<Choice>) => void
  /** What to say if there is none at all. */
  empty: string
  emptyIcon: ReactNode
  /** Whether there is nothing to show because of an error. */
  failed: boolean
  /** Begins the IDs of the menus and fields. */
  id: string
  /** Of every query that counts or lists them. */
  listKey: QueryKey
  nameOf: (item: Item) => string
  noteOf: (item: Item) => string
  onRetry: () => void
  preview?: { label: string; of: (item: Item) => ReactNode }
  query: Choice
  request: EntryRequest
  /** Nothing while they load. */
  rows?: Item[]
  /** On the left of the choice of a state. */
  tabs?: ReactNode
  text: ShownText
  total?: number
}) {
  const visit = useVisit()
  const client = useQueryClient()
  const today = todayAt(useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul')
  const [asking, setAsking] = useState<{
    item: Item
    what: 'delete' | 'stop'
  } | null>(null)
  const [busy, setBusy] = useState(false)

  // Someone deleted the last one of the last page.
  const past = rows?.length === 0 && query.page > 1
  useEffect(() => {
    if (past) change({ page: query.page - 1 })
  })

  /** Sends something about one, and shows the list as the server has it then. */
  const send = async (
    item: Item,
    [path, method]: [string, string],
    done: ((answer: Item) => string) | null,
    failure: string,
    body?: object,
  ) => {
    if (busy) return
    setBusy(true)
    try {
      const answer = await request<Item>(`/${item.id}${path}`, method, body)
      if (done) showToast(done(answer))
    } catch (cause) {
      // Someone else was faster. The list tells what is left to do.
      const settled =
        cause instanceof ContentRequestError &&
        [404, 409, 410].includes(cause.status)
      if (!settled) showToast(failure, 'error')
    }
    const after = beside(rows?.map((row) => row.id) ?? [], item.id)
    await client.invalidateQueries({ queryKey: listKey })
    setBusy(false)
    setAsking(null)
    // Whoever moves one goes on with the button that they have pressed.
    if (path === '/move') return
    focusFirst([
      ...[item.id, after].flatMap((one) => [
        `#${id}-row-${one}`,
        `#${id}-card-${one}`,
      ]),
      `[data-add="${id}"]`,
    ])
  }

  const addButton = (
    <Button
      data-add={id}
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => visit(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const message = failed ? (
    <ListMessage failed icon={<WifiSlashIcon size={24} />} title={text.failed}>
      <Button
        icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
        onClick={onRetry}
        variant="secondary"
      >
        {text.retry}
      </Button>
    </ListMessage>
  ) : rows?.length === 0 && !past ? (
    query.showing ? (
      <ListMessage icon={<MagnifyingGlassIcon size={24} />} title={text.none}>
        <Button onClick={() => change({ showing: '' })} variant="secondary">
          {text.clear}
        </Button>
      </ListMessage>
    ) : (
      <ListMessage icon={emptyIcon} title={empty}>
        {addButton}
      </ListMessage>
    )
  ) : null

  const stateField = (
    <SelectField
      hideLabel
      id={`${id}-showing`}
      label={text.showing.label}
      onChange={(showing) => change({ showing })}
      options={[
        { label: text.showing.all, value: '' },
        ...SHOWINGS.map((state) => ({
          label: text.showing[state],
          value: state,
        })),
      ]}
      value={query.showing}
    />
  )

  return (
    <PageBody
      action={
        <>
          {action}
          {addButton}
        </>
      }
      title={text.title}
    >
      {above}
      <Flex
        alignItems={['stretch', 'center']}
        flexDirection={['column', 'row']}
        gap="16px"
        justifyContent="space-between"
      >
        {tabs}
        <Box flexShrink={0} w={['100%', tabs ? '160px' : '180px']}>
          {stateField}
        </Box>
      </Flex>
      {total > 0 && (
        <Flex display={['flex', 'none']} justifyContent="flex-end">
          <Text color="$caption" typography="caption">
            {text.total(total)}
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
        <Box aria-busy={!rows}>
          <ShownRows
            addressOf={(item) => addressOf(item.id)}
            first={(query.page - 1) * query.pageSize}
            id={id}
            nameOf={nameOf}
            noteOf={noteOf}
            onDelete={(item) => setAsking({ item, what: 'delete' })}
            onMove={(item, by) =>
              void send(item, ['/move', 'POST'], null, text.saveFailed, {
                up: by < 0,
              })
            }
            onShowAgain={(item) =>
              void send(
                item,
                ['/show', 'POST'],
                ({ showing }) =>
                  text.shownAgain[showing === 'planned' ? 'planned' : 'now'],
                text.showAgainFailed,
              )
            }
            onStop={(item) => setAsking({ item, what: 'stop' })}
            preview={preview}
            rows={rows}
            sortable={!query.showing}
            text={text}
            today={today}
            total={total}
          />
        </Box>
      )}
      {total > 0 && (
        <ListPages
          onChange={(page) => change({ page })}
          onPageSize={(pageSize) => change({ pageSize })}
          page={query.page}
          pageSize={query.pageSize}
          total={total}
          totalText={text.total(total)}
        />
      )}
      {asking?.what === 'stop' && (
        <StopShowing
          busy={busy}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void send(
              asking.item,
              ['/stop', 'POST'],
              () => text.stopped,
              text.stopFailed,
            )
          }
          text={text}
        />
      )}
      {asking?.what === 'delete' && (
        <DeleteEntry
          busy={busy}
          name={nameOf(asking.item)}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void send(
              asking.item,
              ['', 'DELETE'],
              () => text.deleted,
              text.deleteFailed,
            )
          }
          shown={asking.item.showing === 'shown'}
          text={text}
        />
      )}
    </PageBody>
  )
}
